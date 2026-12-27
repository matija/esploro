use super::body::{collect_limited, CollectError};
use super::MAX_HTTP_BODY_BYTES;
use http::{header, Request, StatusCode};
use http_body::Body;

pub(super) const DESKTOP_HOST: &str = "127.0.0.1:19482";

pub async fn guard<B: Body>(
    request: Request<B>,
    token: &str,
) -> Result<Request<Vec<u8>>, StatusCode>
where
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    guard_host(request, token, DESKTOP_HOST).await
}

async fn guard_host<B: Body>(
    request: Request<B>,
    token: &str,
    host: &str,
) -> Result<Request<Vec<u8>>, StatusCode>
where
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let headers = request.headers();
    let mut hosts = headers.get_all(header::HOST).iter();
    if hosts.next().map(|value| value.as_bytes()) != Some(host.as_bytes())
        || hosts.next().is_some()
        || headers.contains_key(header::ORIGIN)
    {
        return Err(StatusCode::FORBIDDEN);
    }
    let mut authorizations = headers.get_all(header::AUTHORIZATION).iter();
    let supplied = authorizations
        .next()
        .and_then(|value| value.as_bytes().strip_prefix(b"Bearer "))
        .ok_or(StatusCode::UNAUTHORIZED)?;
    if token.is_empty()
        || authorizations.next().is_some()
        || !constant_time_eq(supplied, token.as_bytes())
    {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let (parts, body) = request.into_parts();
    let body = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        collect_limited(body, MAX_HTTP_BODY_BYTES),
    )
    .await
    .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
    .map_err(|error| match error {
        CollectError::LengthLimit => StatusCode::PAYLOAD_TOO_LARGE,
        CollectError::Body(_) => StatusCode::BAD_REQUEST,
    })?;
    Ok(Request::from_parts(parts, body))
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (left, right) in left.iter().zip(right) {
        difference |= left ^ right;
    }
    std::hint::black_box(difference) == 0
}

pub use super::dispatch::PROTOCOL_VERSION;
use super::dispatch::{self, Caller, Outcome};
use std::sync::Arc;

pub async fn handle<B: Body>(request: Request<B>, token: &str) -> http::Response<Vec<u8>>
where
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    handle_with_tools(request, token, DESKTOP_HOST, &Arc::default(), None).await
}

pub(crate) async fn handle_with_tools<B: Body>(
    request: Request<B>,
    token: &str,
    host: &str,
    caller: &Arc<Caller>,
    tools: Option<&Arc<super::tools::ToolState>>,
) -> http::Response<Vec<u8>>
where
    B::Error: Into<Box<dyn std::error::Error + Send + Sync>>,
{
    let request = match guard_host(request, token, host).await {
        Ok(request) => request,
        Err(status) => {
            let mut result = response(status, None);
            result
                .headers_mut()
                .insert(header::CONNECTION, "close".parse().unwrap());
            return result;
        }
    };
    if request.uri().path() != "/mcp" {
        return response(StatusCode::NOT_FOUND, None);
    }
    if request.method() != http::Method::POST {
        let mut result = response(StatusCode::METHOD_NOT_ALLOWED, None);
        result
            .headers_mut()
            .insert(header::ALLOW, "POST".parse().unwrap());
        return result;
    }
    let headers = request.headers();
    let single_header = |name: &str| {
        let mut values = headers.get_all(name).iter();
        let value = values.next()?.to_str().ok()?;
        if values.next().is_some() {
            None
        } else {
            Some(value)
        }
    };
    if !single_header("content-type").is_some_and(|value| {
        value
            .split(';')
            .next()
            .unwrap()
            .trim()
            .eq_ignore_ascii_case("application/json")
    }) {
        return response(StatusCode::UNSUPPORTED_MEDIA_TYPE, None);
    }
    let accepts = |media: &str| {
        headers.get_all(header::ACCEPT).iter().any(|value| {
            value.to_str().is_ok_and(|value| {
                value.split(',').any(|entry| {
                    let mut parts = entry.split(';');
                    parts.next().unwrap().trim().eq_ignore_ascii_case(media)
                        && parts.all(|part| {
                            !part.trim().starts_with("q=")
                                || part.trim()[2..]
                                    .parse::<f32>()
                                    .is_ok_and(|q| q > 0.0 && q <= 1.0)
                        })
                })
            })
        })
    };
    if !accepts("application/json") || !accepts("text/event-stream") {
        return response(StatusCode::NOT_ACCEPTABLE, None);
    }
    if headers.contains_key("mcp-protocol-version")
        && single_header("mcp-protocol-version") != Some(PROTOCOL_VERSION)
    {
        return response(StatusCode::BAD_REQUEST, None);
    }
    let message = match dispatch::parse(request.body()) {
        Ok(message) => message,
        Err(error) => return response(StatusCode::BAD_REQUEST, Some(error)),
    };
    if message.method() != "initialize" && !headers.contains_key("mcp-protocol-version") {
        return response(StatusCode::BAD_REQUEST, None);
    }
    match dispatch::dispatch(message, caller, tools).await {
        Outcome::Response(message) => response(
            if message["id"].is_null() {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::OK
            },
            Some(message),
        ),
        Outcome::Notification => response(StatusCode::ACCEPTED, None),
        Outcome::Stopped => response(StatusCode::UNAUTHORIZED, None),
    }
}

fn response(status: StatusCode, body: Option<serde_json::Value>) -> http::Response<Vec<u8>> {
    let mut builder = http::Response::builder().status(status);
    if body.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }
    builder
        .body(
            body.map(|body| serde_json::to_vec(&body).unwrap())
                .unwrap_or_default(),
        )
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::body::Full;

    const TOKEN: &str = "0123456789abcdef";

    fn request() -> http::request::Builder {
        Request::builder()
            .method("POST")
            .uri("/mcp")
            .header(header::HOST, "127.0.0.1:19482")
            .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
    }

    async fn post(body: &str) -> http::Response<Vec<u8>> {
        handle(
            request()
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json, text/event-stream")
                .header("mcp-protocol-version", PROTOCOL_VERSION)
                .body(Full::new(body.as_bytes()))
                .unwrap(),
            TOKEN,
        )
        .await
    }

    fn json(response: &http::Response<Vec<u8>>) -> serde_json::Value {
        serde_json::from_slice(response.body()).unwrap()
    }

    #[tokio::test]
    async fn incomplete_body_expires_and_closes_connection() {
        struct PendingBody;
        impl Body for PendingBody {
            type Data = hyper::body::Bytes;
            type Error = std::convert::Infallible;
            fn poll_frame(
                self: std::pin::Pin<&mut Self>,
                _: &mut std::task::Context<'_>,
            ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>>
            {
                std::task::Poll::Pending
            }
        }
        let started = tokio::time::Instant::now();
        let response = tokio::time::timeout(
            std::time::Duration::from_secs(7),
            handle(request().body(PendingBody).unwrap(), TOKEN),
        )
        .await
        .unwrap();
        assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
        assert_eq!(response.headers()[header::CONNECTION], "close");
        assert!(started.elapsed() >= std::time::Duration::from_secs(5));
    }

    #[tokio::test]
    async fn tools_require_authentication_and_validate_arguments() {
        for (name, arguments) in [
            ("list_connections", serde_json::json!({})),
            (
                "inspect_schema",
                serde_json::json!({"connectionId":"saved"}),
            ),
        ] {
            let body = serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":arguments}}).to_string();
            let unauthorized = handle(
                Request::builder()
                    .method("POST")
                    .uri("/mcp")
                    .header(header::HOST, "127.0.0.1:19482")
                    .header(header::AUTHORIZATION, "Bearer wrong")
                    .body(Full::new(body.as_bytes()))
                    .unwrap(),
                TOKEN,
            )
            .await;
            assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);
            assert!(unauthorized.body().is_empty());
            let authenticated = post(&body).await;
            assert_eq!(json(&authenticated)["result"]["isError"], true);
            assert!(json(&authenticated)["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("Application is unavailable"));
        }
        for params in [
            serde_json::json!({"name":"inspect_schema","arguments":{}}),
            serde_json::json!({"name":"inspect_schema","arguments":{"connectionId":""}}),
            serde_json::json!({"name":"inspect_schema","arguments":{"connectionId":1}}),
            serde_json::json!({"name":"inspect_schema","arguments":{"sessionId":"saved"}}),
            serde_json::json!({"name":"list_connections","arguments":{"password":"secret"}}),
            serde_json::json!({"name":"unknown"}),
        ] {
            let response = post(
                &serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":params})
                    .to_string(),
            )
            .await;
            assert_eq!(json(&response)["error"]["code"], -32602);
        }
    }

    #[tokio::test]
    async fn handshake_and_version_negotiation() {
        for version in [PROTOCOL_VERSION, "unknown"] {
            let body = serde_json::json!({"jsonrpc":"2.0", "id":1, "method":"initialize",
                "params":{"protocolVersion":version,"capabilities":{},"clientInfo":{"name":"test","version":"1"}}}).to_string();
            let response = handle(
                request()
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::ACCEPT, "application/json, text/event-stream")
                    .body(Full::new(body.as_bytes()))
                    .unwrap(),
                TOKEN,
            )
            .await;
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(
                json(&response)["result"]["protocolVersion"],
                PROTOCOL_VERSION
            );
            assert_eq!(
                json(&response)["result"]["capabilities"],
                serde_json::json!({"tools":{}})
            );
            assert!(!response.headers().contains_key("mcp-session-id"));
        }
    }

    #[tokio::test]
    async fn notifications_ping_and_discovery() {
        for method in ["notifications/initialized", "notifications/unknown"] {
            let response = post(&format!(r#"{{"jsonrpc":"2.0","method":"{method}"}}"#)).await;
            assert_eq!(response.status(), StatusCode::ACCEPTED);
            assert!(response.body().is_empty());
        }
        for (method, result) in [
            ("ping", serde_json::json!({})),
            (
                "tools/list",
                serde_json::json!({"tools":super::super::tools::definitions()}),
            ),
        ] {
            let response = post(&format!(
                r#"{{"jsonrpc":"2.0","id":"abc","method":"{method}"}}"#
            ))
            .await;
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
            assert_eq!(
                json(&response),
                serde_json::json!({"jsonrpc":"2.0","id":"abc","result":result})
            );
        }
    }

    #[tokio::test]
    async fn protocol_errors() {
        for (body, code) in [
            ("{", -32700),
            ("[]", -32600),
            ("null", -32600),
            (r#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#, -32600),
            (r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#, -32600),
            (r#"{"jsonrpc":"2.0","id":true,"method":"ping"}"#, -32600),
            (r#"{"jsonrpc":"2.0","id":1,"method":"unknown"}"#, -32601),
            (
                r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
                -32602,
            ),
            (
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{"cursor":1}}"#,
                -32602,
            ),
        ] {
            assert_eq!(json(&post(body).await)["error"]["code"], code, "{body}");
        }
    }

    #[tokio::test]
    async fn transport_headers_and_guard() {
        for (name, value, status) in [
            (
                "content-type",
                "text/plain",
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ),
            ("accept", "application/json", StatusCode::NOT_ACCEPTABLE),
            (
                "accept",
                "application/json, text/event-stream;q=0",
                StatusCode::NOT_ACCEPTABLE,
            ),
            ("mcp-protocol-version", "unknown", StatusCode::BAD_REQUEST),
            ("authorization", "Bearer wrong", StatusCode::UNAUTHORIZED),
        ] {
            let mut req = request()
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json, text/event-stream")
                .header("mcp-protocol-version", PROTOCOL_VERSION)
                .body(Full::new(&b"{}"[..]))
                .unwrap();
            req.headers_mut().insert(
                http::HeaderName::from_bytes(name.as_bytes()).unwrap(),
                value.parse().unwrap(),
            );
            assert_eq!(handle(req, TOKEN).await.status(), status);
        }
        let response = handle(
            request().method("GET").body(Full::new(&b""[..])).unwrap(),
            TOKEN,
        )
        .await;
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers()[header::ALLOW], "POST");
    }

    #[tokio::test]
    async fn accepts_valid_requests_and_preserves_request() {
        let body = vec![b'x'; MAX_HTTP_BODY_BYTES];
        let guarded = guard(request().body(Full::new(body.as_slice())).unwrap(), TOKEN)
            .await
            .unwrap();
        assert_eq!(guarded.method(), "POST");
        assert_eq!(guarded.uri(), "/mcp");
        assert_eq!(guarded.body(), &body);
    }

    #[tokio::test]
    async fn rejects_missing_wrong_and_duplicate_tokens() {
        for authorization in [
            None,
            Some("Bearer wrong"),
            Some("Bearer 0123456789abcdeg"),
            Some("Basic 0123456789abcdef"),
            Some("Bearer "),
        ] {
            let mut builder = Request::builder().header(header::HOST, "127.0.0.1:19482");
            if let Some(value) = authorization {
                builder = builder.header(header::AUTHORIZATION, value);
            }
            assert_eq!(
                guard(builder.body(Full::new(&b""[..])).unwrap(), TOKEN)
                    .await
                    .unwrap_err(),
                StatusCode::UNAUTHORIZED
            );
        }
        assert_eq!(
            guard(
                request()
                    .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
                    .body(Full::new(&b""[..]))
                    .unwrap(),
                TOKEN
            )
            .await
            .unwrap_err(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            guard(request().body(Full::new(&b""[..])).unwrap(), "")
                .await
                .unwrap_err(),
            StatusCode::UNAUTHORIZED
        );
    }

    #[tokio::test]
    async fn rejects_missing_wrong_and_duplicate_hosts() {
        for host in [
            None,
            Some("localhost:19482"),
            Some("127.0.0.1"),
            Some("127.0.0.1:19483"),
            Some("127.0.0.1:19482, 127.0.0.1:19482"),
        ] {
            let mut builder =
                Request::builder().header(header::AUTHORIZATION, format!("Bearer {TOKEN}"));
            if let Some(value) = host {
                builder = builder.header(header::HOST, value);
            }
            assert_eq!(
                guard(builder.body(Full::new(&b""[..])).unwrap(), TOKEN)
                    .await
                    .unwrap_err(),
                StatusCode::FORBIDDEN
            );
        }
        assert_eq!(
            guard(
                request()
                    .header(header::HOST, "127.0.0.1:19482")
                    .body(Full::new(&b""[..]))
                    .unwrap(),
                TOKEN
            )
            .await
            .unwrap_err(),
            StatusCode::FORBIDDEN
        );
    }

    #[tokio::test]
    async fn rejects_any_origin() {
        for origin in ["", "null", "http://127.0.0.1:19482"] {
            assert_eq!(
                guard(
                    request()
                        .header(header::ORIGIN, origin)
                        .body(Full::new(&b""[..]))
                        .unwrap(),
                    TOKEN
                )
                .await
                .unwrap_err(),
                StatusCode::FORBIDDEN
            );
        }
    }

    #[tokio::test]
    async fn rejects_oversized_bodies_without_trusting_content_length() {
        let body = vec![b'x'; MAX_HTTP_BODY_BYTES + 1];
        for length in [None, Some("0")] {
            let mut builder = request();
            if let Some(value) = length {
                builder = builder.header(header::CONTENT_LENGTH, value);
            }
            assert_eq!(
                guard(builder.body(Full::new(body.as_slice())).unwrap(), TOKEN)
                    .await
                    .unwrap_err(),
                StatusCode::PAYLOAD_TOO_LARGE
            );
        }
    }
}
