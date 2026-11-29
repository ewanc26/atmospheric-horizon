//! End-to-end tests of the `atmospheric-bridge` binary: spawn it on a free
//! loopback port and speak plain HTTP/1.1 to it over TCP, the way a host
//! plugin's `wasi:http` client would.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

fn temp_dir(tag: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "atmospheric-bridge-bin-{tag}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn bridge_command(tag: &str, listen: &str, token: Option<&str>) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_atmospheric-bridge"));
    command
        .arg("--data-dir")
        .arg(temp_dir(tag))
        .arg("--listen")
        .arg(listen)
        .arg("--no-browser")
        .env_remove("ATMOSPHERIC_BRIDGE_ADDR")
        .env_remove("ATMOSPHERIC_BRIDGE_TOKEN");
    if let Some(token) = token {
        command.env("ATMOSPHERIC_BRIDGE_TOKEN", token);
    }
    command
}

/// Kill the child after 60 seconds so a misbehaving bridge fails the test
/// rather than hanging CI.
fn watchdog(child: Child) -> Arc<Mutex<Child>> {
    let child = Arc::new(Mutex::new(child));
    let guard = Arc::clone(&child);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        if let Ok(mut child) = guard.lock() {
            let _ = child.kill();
        }
    });
    child
}

/// One HTTP/1.1 request with `Connection: close`; returns status and JSON.
fn request(
    address: SocketAddr,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&str>,
) -> (u16, Value) {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n");
    if let Some(token) = token {
        head.push_str(&format!("Authorization: Bearer {token}\r\n"));
    }
    let body = body.unwrap_or("");
    if method == "POST" {
        head.push_str("Content-Type: application/json\r\n");
    }
    head.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    stream.write_all(head.as_bytes()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let (head, body) = response.split_once("\r\n\r\n").expect("an HTTP response");
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .expect("a status code");
    let body = serde_json::from_str(body).unwrap_or(Value::Null);
    (status, body)
}

#[test]
fn serves_commands_and_events_over_loopback_tcp_then_exits_on_shutdown() {
    let token = "process-test-token";
    let child = bridge_command("serve", "127.0.0.1:0", Some(token))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn the bridge binary");
    let child = watchdog(child);
    let (stdout, stderr) = {
        let mut child = child.lock().unwrap();
        (child.stdout.take().unwrap(), child.stderr.take().unwrap())
    };

    // The first stdout line names the bound port.
    let mut line = String::new();
    BufReader::new(stdout).read_line(&mut line).unwrap();
    let announced: Value = serde_json::from_str(&line).expect("a JSON listen line");
    let address: SocketAddr = announced["listen"].as_str().unwrap().parse().unwrap();
    assert!(address.ip().is_loopback());
    assert_ne!(address.port(), 0);

    let (status, health) = request(address, "GET", "/healthz", None, None);
    assert_eq!(status, 200, "{health}");
    assert_eq!(health["worker"], json!("running"));

    let (status, _) = request(address, "GET", "/events", None, None);
    assert_eq!(status, 401);

    let (status, ack) = request(
        address,
        "POST",
        "/command",
        Some(token),
        Some("\"ServerAccountStatus\""),
    );
    assert_eq!(status, 202, "{ack}");
    let cursor = ack["cursor"].as_u64().unwrap();

    let deadline = Instant::now() + Duration::from_secs(20);
    let mut after = cursor;
    let event = loop {
        assert!(Instant::now() < deadline, "no ServerAccount event");
        let (status, page) = request(
            address,
            "GET",
            &format!("/events?after={after}&wait_ms=1000"),
            Some(token),
            None,
        );
        assert_eq!(status, 200, "{page}");
        let found = page["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["event"].get("ServerAccount").is_some())
            .cloned();
        if let Some(entry) = found {
            break entry["event"].clone();
        }
        after = page["next"].as_u64().unwrap();
    };
    assert_eq!(
        event,
        json!({ "ServerAccount": { "state": "LoggedOut", "handle": null, "did": null } })
    );

    // A client companion speaks the same externally tagged wire over plain
    // TCP, without serde. No identity service is configured here, so the
    // per-player status reply is a local failure, not a network login.
    let player_command = r#"{"PlayerSessionStatus":{"request_id":7,"player_uuid":"00000000-0000-4000-8000-000000000001","player_name":"Alex"}}"#;
    let (status, ack) = request(
        address,
        "POST",
        "/command",
        Some(token),
        Some(player_command),
    );
    assert_eq!(status, 202, "{ack}");
    let player_cursor = ack["cursor"].as_u64().unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut after = player_cursor;
    let player_event = loop {
        assert!(Instant::now() < deadline, "no PlayerSessionStatus event");
        let (status, page) = request(
            address,
            "GET",
            &format!("/events?after={after}&wait_ms=1000"),
            Some(token),
            None,
        );
        assert_eq!(status, 200, "{page}");
        let found = page["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["event"].get("PlayerSessionStatus").is_some())
            .cloned();
        if let Some(entry) = found {
            break entry["event"].clone();
        }
        after = page["next"].as_u64().unwrap();
    };
    let reply = &player_event["PlayerSessionStatus"];
    assert_eq!(reply["request_id"], json!(7));
    assert_eq!(
        reply["player_uuid"],
        json!("00000000-0000-4000-8000-000000000001")
    );
    assert_eq!(reply["player_name"], json!("Alex"));

    // A capability-looking URL inside a command must never reach stderr.
    let secret_url = "https://auth.example/authorize?secret=process-one-time";
    let post_with_url = format!(
        r#"{{"PlayerPostText":{{"request_id":8,"player_uuid":"00000000-0000-4000-8000-000000000001","player_name":"Alex","text":"{secret_url}"}}}}"#
    );
    let (status, _) = request(
        address,
        "POST",
        "/command",
        Some(token),
        Some(&post_with_url),
    );
    assert_eq!(status, 202);

    // Shutdown is a supervisor signal, not a guest command.
    let (status, reply) = request(
        address,
        "POST",
        "/command",
        Some(token),
        Some("\"Shutdown\""),
    );
    assert_eq!(status, 403, "{reply}");
    assert_eq!(reply["error"], json!("command_denied"));

    let pid = child.lock().unwrap().id();
    let signal = Command::new("kill")
        .arg("-TERM")
        .arg(pid.to_string())
        .status()
        .expect("send SIGTERM");
    assert!(signal.success());

    // The process exits cleanly once the worker has stopped.
    let deadline = Instant::now() + Duration::from_secs(20);
    let exit = loop {
        if let Some(exit) = child.lock().unwrap().try_wait().unwrap() {
            break exit;
        }
        assert!(Instant::now() < deadline, "the bridge did not exit");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(exit.success(), "{exit:?}");

    // Diagnostics never echo the token.
    let mut diagnostics = String::new();
    BufReader::new(stderr)
        .read_to_string(&mut diagnostics)
        .unwrap();
    assert!(
        diagnostics.contains("bearer auth required"),
        "{diagnostics}"
    );
    assert!(!diagnostics.contains(token), "{diagnostics}");
    assert!(!diagnostics.contains(secret_url), "{diagnostics}");
    assert!(!diagnostics.contains("process-one-time"), "{diagnostics}");
}

#[test]
fn refuses_to_start_without_a_token() {
    let output = bridge_command("notoken", "127.0.0.1:0", None)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run the bridge binary");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("ATMOSPHERIC_BRIDGE_TOKEN is required"),
        "{stderr}"
    );

    let output = bridge_command("emptytoken", "127.0.0.1:0", Some("   "))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run the bridge binary");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("ATMOSPHERIC_BRIDGE_TOKEN is empty"),
        "{stderr}"
    );
}

#[test]
fn refuses_a_non_loopback_listen_address() {
    let output = bridge_command("refuse", "0.0.0.0:0", None)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run the bridge binary");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("non-loopback"), "{stderr}");
}
