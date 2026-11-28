//! Loopback HTTP bridge for the atmospheric worker (Pumpkin port stage 1A).
//!
//! Runs the unchanged worker in-process and serves its Command/Event JSON on
//! a localhost-only HTTP listener (see the crate docs for the routes). The
//! stdio `atmospheric-worker` binary is untouched and remains the Horizon
//! attach path.
//!
//! Usage: `atmospheric-bridge --data-dir <path> [--listen <ip:port>] [--no-browser]`
//!
//! - `--data-dir <path>` — the worker's storage folder (or
//!   `ATMOSPHERIC_DATA_DIR`);
//! - `--listen <ip:port>` — a loopback address (or `ATMOSPHERIC_BRIDGE_ADDR`;
//!   default `127.0.0.1:8788`; port 0 picks a free port);
//! - `--no-browser` — never open the system browser for OAuth logins;
//! - `ATMOSPHERIC_BRIDGE_TOKEN` — when set and non-empty, `/command` and
//!   `/events` require `Authorization: Bearer <token>`. It is read from the
//!   environment only, never from the command line (which `ps` shows), and
//!   is never printed.
//!
//! Once bound, one JSON line `{"listen":"<ip:port>"}` goes to stdout so a
//! supervisor can find a port-0 listener; all other diagnostics go to
//! stderr. `Shutdown` over HTTP, SIGINT or SIGTERM stops the worker and then
//! the listener.

use std::path::PathBuf;
use std::sync::Arc;

use atmospheric::worker::WorkerOptions;
use atmospheric_bridge::journal::buffer::DEFAULT_CAPACITY;
use atmospheric_bridge::listen::address::DEFAULT_LISTEN;
use atmospheric_bridge::{Bridge, Settings, allowed_hosts, loopback, router};

const USAGE: &str =
    "usage: atmospheric-bridge --data-dir <path> [--listen <ip:port>] [--no-browser]";

struct Args {
    data_dir: PathBuf,
    listen: String,
    no_browser: bool,
}

fn parse_args() -> Args {
    let mut data_dir: Option<PathBuf> = None;
    let mut listen: Option<String> = None;
    let mut no_browser = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data-dir" => match args.next() {
                Some(value) => data_dir = Some(PathBuf::from(value)),
                None => exit_usage("--data-dir needs a path"),
            },
            "--listen" => match args.next() {
                Some(value) => listen = Some(value),
                None => exit_usage("--listen needs an ip:port"),
            },
            "--no-browser" => no_browser = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            other => exit_usage(&format!("unknown argument: {other}")),
        }
    }
    let data_dir = data_dir
        .or_else(|| std::env::var_os("ATMOSPHERIC_DATA_DIR").map(PathBuf::from))
        .unwrap_or_else(|| exit_usage("no data dir: pass --data-dir or set ATMOSPHERIC_DATA_DIR"));
    let listen = listen
        .or_else(|| std::env::var("ATMOSPHERIC_BRIDGE_ADDR").ok())
        .unwrap_or_else(|| DEFAULT_LISTEN.to_owned());
    Args {
        data_dir,
        listen,
        no_browser,
    }
}

fn exit_usage(message: &str) -> ! {
    eprintln!("atmospheric-bridge: {message}\n{USAGE}");
    std::process::exit(2);
}

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("atmospheric-bridge: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = parse_args();
    let address = loopback(&args.listen)?;
    let token = std::env::var("ATMOSPHERIC_BRIDGE_TOKEN")
        .ok()
        .map(|token| token.trim().to_owned())
        .filter(|token| !token.is_empty());

    // Bind before starting the worker, so a taken port fails fast.
    let listener = tokio::net::TcpListener::bind(address).await?;
    let bound = listener.local_addr()?;

    let mut options = WorkerOptions::new(args.data_dir);
    if args.no_browser {
        options = options.no_browser();
    }
    let bridge = Bridge::start(options, DEFAULT_CAPACITY)?;

    let app = router(
        Arc::clone(&bridge),
        Settings {
            allowed_hosts: allowed_hosts(bound.port()),
            token: token.clone(),
        },
    );

    println!("{}", serde_json::json!({ "listen": bound.to_string() }));
    eprintln!(
        "atmospheric-bridge: listening on http://{bound} (bearer auth {})",
        if token.is_some() { "on" } else { "off" }
    );
    if token.is_none() {
        eprintln!(
            "atmospheric-bridge: ATMOSPHERIC_BRIDGE_TOKEN is not set; any local process can send commands"
        );
    }

    // Signals ask the worker to stop; the listener then stops once the worker
    // has ended, whatever ended it.
    let signal_bridge = Arc::clone(&bridge);
    tokio::spawn(async move {
        shutdown_signal().await;
        signal_bridge.shutdown();
    });
    let stopped_bridge = Arc::clone(&bridge);
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            stopped_bridge.journal().wait_stopped().await;
        })
        .await?;

    bridge.join();
    eprintln!("atmospheric-bridge: worker stopped");
    Ok(())
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut terminate) => {
                tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = terminate.recv() => {}
                }
            }
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
