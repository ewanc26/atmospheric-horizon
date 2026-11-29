//! The worker URL, checked to be loopback-only.
//!
//! The plugin uses `wasi:sockets` through `std::net::TcpStream`, so Pumpkin
//! enforces `network.loopback` at `connect(2)`. The parser here is a second
//! check: only a plain-HTTP, explicitly ported, literal loopback address is
//! accepted, which also avoids DNS (`network.dns`) and authority injection.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

/// A parsed `http://<loopback>:<port>/command` worker URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    /// `host:port` exactly as sent in the request's `Host` header.
    pub authority: String,
    /// The resolved loopback address used for `connect(2)`.
    pub address: SocketAddr,
    /// The path prefix before `/command`. Empty for a root `/command` route,
    /// otherwise starting with `/` and never ending in `/`.
    pub base_path: String,
}

impl Endpoint {
    /// Parse and validate a worker URL. Only `http` is accepted (the worker
    /// listens on loopback, so TLS adds nothing); the host must be an IPv4
    /// address in `127.0.0.0/8` or `[::1]`; the port must be explicit.
    pub fn parse(url: &str) -> Result<Self, String> {
        let url = url.trim();
        let rest = url
            .strip_prefix("http://")
            .ok_or_else(|| format!("worker_url must start with http:// (got {url:?})"))?;
        let (authority, path) = match rest.find('/') {
            Some(index) => rest.split_at(index),
            None => (rest, "/"),
        };
        if authority.contains('@') {
            return Err("worker_url must not contain credentials; use worker_token".into());
        }
        if path.contains(['?', '#']) {
            return Err("worker_url must not contain a query or fragment".into());
        }
        let (host, port) = split_authority(authority)?;
        let ip = parse_literal_loopback(host)?;
        let address = SocketAddr::new(ip, port);
        let path = path.trim_end_matches('/');
        let Some(base_path) = path.strip_suffix("/command") else {
            return Err("worker_url must end in /command".into());
        };
        Ok(Self {
            authority: authority.to_string(),
            address,
            base_path: base_path.to_string(),
        })
    }

    /// The path of a sibling bridge route, e.g. `events` or `state`.
    pub fn route(&self, name: &str) -> String {
        format!("{}/{name}", self.base_path)
    }
}

/// Split `host:port`, rejecting malformed or missing ports.
fn split_authority(authority: &str) -> Result<(&str, u16), String> {
    if authority.is_empty() {
        return Err("worker_url has no host".into());
    }
    let (host, port) = if let Some(inner) = authority.strip_prefix('[') {
        let end = inner
            .find(']')
            .ok_or_else(|| "worker_url has an unclosed IPv6 bracket".to_string())?;
        let after = &inner[end + 1..];
        let port = after
            .strip_prefix(':')
            .ok_or_else(|| "worker_url has no port".to_string())?;
        (&authority[1..=end], port)
    } else {
        authority
            .rsplit_once(':')
            .ok_or_else(|| "worker_url must include a port".to_string())?
    };
    let port = port
        .parse::<u16>()
        .map_err(|_| format!("worker_url port {port:?} is not a valid port"))?;
    if port == 0 {
        return Err("worker_url port 0 is not connectable".into());
    }
    Ok((host, port))
}

/// Accept only literal loopback IPs: no DNS lookup, no host allowlist bypass.
fn parse_literal_loopback(host: &str) -> Result<IpAddr, String> {
    let ip: IpAddr = host
        .parse()
        .map_err(|_| format!("worker_url host {host:?} must be a literal loopback IP"))?;
    let loopback = match ip {
        IpAddr::V4(ip) => ip.is_loopback(),
        IpAddr::V6(ip) => ip == Ipv4Addr::LOCALHOST.to_ipv6_mapped() || ip.is_loopback(),
    };
    if !loopback {
        return Err(format!("worker_url host {host:?} is not loopback"));
    }
    Ok(ip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_literal_loopback_hosts() {
        let endpoint = Endpoint::parse("http://127.0.0.1:8787/command").unwrap();
        assert_eq!(endpoint.authority, "127.0.0.1:8787");
        assert_eq!(endpoint.base_path, "");
        assert_eq!(endpoint.route("events"), "/events");
        assert_eq!(
            Endpoint::parse("http://127.8.9.10:9000/v1/command")
                .unwrap()
                .base_path,
            "/v1"
        );
        assert_eq!(
            Endpoint::parse("http://[::1]:8787/command")
                .unwrap()
                .address,
            SocketAddr::new(IpAddr::V6(std::net::Ipv6Addr::LOCALHOST), 8787)
        );
    }

    #[test]
    fn rejects_everything_else() {
        for url in [
            "https://127.0.0.1:8787/command",
            "http://example.com/command",
            "http://localhost:8787/command",
            "http://10.0.0.1:8787/command",
            "http://0.0.0.0:8787/command",
            "http://[::2]:8787/command",
            "http://user:pass@127.0.0.1/command",
            "http://127.0.0.1@evil.example/command",
            "http://127.0.0.1:0/command",
            "http://127.0.0.1:99999/command",
            "http://127.0.0.1:port/command",
            "http://127.0.0.1/command?x=1",
            "http://127.0.0.1/events",
            "http:///command",
        ] {
            assert!(Endpoint::parse(url).is_err(), "{url} was accepted");
        }
    }
}
