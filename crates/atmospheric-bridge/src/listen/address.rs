//! Loopback-only listen addresses and the matching `Host` allowlist.
//!
//! The bridge carries the worker's full command surface (including
//! `SaveConfig` with credentials), so it refuses to bind anything but a
//! loopback address. Binding loopback alone does not stop a browser page from
//! reaching it through DNS rebinding, so every request must also name the
//! loopback host and bound port in its `Host` header.

use std::net::SocketAddr;

/// The default listen address: IPv4 loopback, next to the identity service's
/// 8787.
pub const DEFAULT_LISTEN: &str = "127.0.0.1:8788";

/// Parse a listen address and require it to be loopback (`127.0.0.0/8` or
/// `::1`). Port 0 is allowed and means "any free port".
pub fn loopback(text: &str) -> Result<SocketAddr, String> {
    let address: SocketAddr = text
        .trim()
        .parse()
        .map_err(|_| format!("not a socket address (ip:port): {text}"))?;
    if !address.ip().is_loopback() {
        return Err(format!(
            "refusing to listen on non-loopback address {address}; use 127.0.0.1 or [::1]"
        ));
    }
    Ok(address)
}

/// The `Host` header values accepted for a listener bound to `port`:
/// `127.0.0.1`, `localhost` and `[::1]`, each with the port (and also without
/// it when the port is 80, which clients omit). Compared ASCII
/// case-insensitively.
pub fn allowed_hosts(port: u16) -> Vec<String> {
    let names = ["127.0.0.1", "localhost", "[::1]"];
    let mut hosts: Vec<String> = names.iter().map(|name| format!("{name}:{port}")).collect();
    if port == 80 {
        hosts.extend(names.iter().map(|name| (*name).to_owned()));
    }
    hosts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_loopback_addresses() {
        assert_eq!(
            loopback("127.0.0.1:8788").unwrap(),
            "127.0.0.1:8788".parse().unwrap()
        );
        assert!(loopback("127.0.0.2:0").is_ok());
        assert!(loopback("[::1]:9000").is_ok());
        assert!(loopback(DEFAULT_LISTEN).is_ok());
    }

    #[test]
    fn refuses_non_loopback_and_malformed_addresses() {
        assert!(
            loopback("0.0.0.0:8788")
                .unwrap_err()
                .contains("non-loopback")
        );
        assert!(loopback("[::]:8788").unwrap_err().contains("non-loopback"));
        assert!(loopback("192.168.1.10:8788").is_err());
        assert!(loopback("localhost:8788").unwrap_err().contains("ip:port"));
        assert!(loopback("127.0.0.1").is_err());
    }

    #[test]
    fn host_allowlist_names_the_bound_port() {
        assert_eq!(
            allowed_hosts(8788),
            ["127.0.0.1:8788", "localhost:8788", "[::1]:8788"]
        );
        assert_eq!(allowed_hosts(80).len(), 6);
        assert!(allowed_hosts(80).contains(&"localhost".to_owned()));
    }
}
