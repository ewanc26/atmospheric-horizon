//! Request guards: the loopback `Host` allowlist and `Origin` rejection on
//! every route, and the mandatory bearer token on the command, event and
//! state routes.

use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;

use super::reply;
use super::router::AppState;

/// Reject any request whose `Host` is not the bound loopback host:port, so a
/// DNS-rebound browser page cannot reach the worker.
pub(super) async fn host(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let allowed = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            let value = value.trim();
            state
                .allowed_hosts
                .iter()
                .any(|host| host.eq_ignore_ascii_case(value))
        });
    if !allowed {
        return reply::error(StatusCode::FORBIDDEN, "forbidden_host");
    }
    next.run(request).await
}

/// Reject every request carrying an `Origin` header, including `null`. A
/// native loopback client has no reason to send one; a browser page does, and
/// this stops both CORS-style calls and DNS rebinding even if `Host` is faked.
pub(super) async fn origin(request: Request, next: Next) -> Response {
    if request.headers().contains_key(header::ORIGIN) {
        return reply::error(StatusCode::FORBIDDEN, "forbidden_origin");
    }
    next.run(request).await
}

/// Every protected route requires `Authorization: Bearer <token>`; there is
/// no open mode.
pub(super) async fn bearer(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    let presented = presented_token(request.headers());
    if !presented.is_some_and(|token| constant_time_eq(token.as_bytes(), state.token.as_bytes())) {
        let mut response = reply::error(StatusCode::UNAUTHORIZED, "unauthorized");
        response.headers_mut().insert(
            header::WWW_AUTHENTICATE,
            HeaderValue::from_static("Bearer realm=\"atmospheric-bridge\""),
        );
        return response;
    }
    next.run(request).await
}

fn presented_token(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("Bearer") {
        return None;
    }
    Some(token.trim())
}

/// Compare without an early exit on the first differing byte (the same
/// pattern as the identity service's admin token check).
fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right)
        .fold(0u8, |mismatch, (left, right)| mismatch | (left ^ right))
        == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_comparison() {
        assert!(constant_time_eq(b"secret", b"secret"));
        assert!(!constant_time_eq(b"secret", b"secreT"));
        assert!(!constant_time_eq(b"secret", b"secrets"));
        assert!(!constant_time_eq(b"", b"x"));
    }

    #[test]
    fn bearer_header_parsing() {
        let mut headers = HeaderMap::new();
        assert_eq!(presented_token(&headers), None);
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer abc"),
        );
        assert_eq!(presented_token(&headers), Some("abc"));
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("bearer  abc "),
        );
        assert_eq!(presented_token(&headers), Some("abc"));
        headers.insert(header::AUTHORIZATION, HeaderValue::from_static("Basic abc"));
        assert_eq!(presented_token(&headers), None);
        headers.insert(header::AUTHORIZATION, HeaderValue::from_static("Bearer"));
        assert_eq!(presented_token(&headers), None);
    }
}
