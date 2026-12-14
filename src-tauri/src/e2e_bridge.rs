//! Test-only HTTP bridge to the real Tauri commands (issue #454).
//!
//! The whole module is compiled out unless the `e2e-bridge` Cargo feature is
//! on, and `start` does nothing unless `RUVOX_E2E_BRIDGE_PORT` is set. A test
//! build of the app therefore carries no bridge symbols, and a release build
//! cannot expose the endpoint even if the variable leaks into its environment.

#![cfg(feature = "e2e-bridge")]

use std::io;
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use tauri::{AppHandle, Manager, Runtime};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::commands::CommandError;
use crate::state::AppState;
use crate::storage::schema::UIConfigPatch;

/// Env var that enables the endpoint. Absent or malformed → no listener.
pub const PORT_ENV: &str = "RUVOX_E2E_BRIDGE_PORT";

const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;
const MAX_HEADER_BYTES: usize = 16 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

// The frontend under test is served from a different localhost port, so the
// browser preflights every invoke. Without these headers the shim's fetch
// never reaches the command layer.
const CORS_HEADERS: &str = concat!(
    "Access-Control-Allow-Origin: *\r\n",
    "Access-Control-Allow-Methods: POST, OPTIONS\r\n",
    "Access-Control-Allow-Headers: content-type\r\n",
);

/// A wildcard CORS policy on a loopback listener would let any page the
/// developer visits invoke real file commands. Requests without an Origin
/// (curl, the Node runner) are fine; web origins must be loopback.
fn origin_allowed(headers: &str) -> bool {
    let Some(origin) = headers.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("origin")
            .then_some(value.trim())
    }) else {
        return true;
    };
    let authority = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"))
        .unwrap_or_default()
        .split('/')
        .next()
        .unwrap_or_default();
    let host = authority
        .rsplit_once(':')
        .map_or(authority, |(host, _)| host)
        .to_ascii_lowercase();
    matches!(host.as_str(), "127.0.0.1" | "localhost")
}

/// Decode the enable switch. Port 0 is rejected: it would pick a random port
/// the test runner cannot know how to reach.
fn bridge_port() -> Option<u16> {
    let raw = std::env::var(PORT_ENV).ok()?;
    match raw.trim().parse::<u16>() {
        Ok(0) => {
            tracing::warn!("e2e bridge: {PORT_ENV}=0 is not a connectable port; bridge disabled");
            None
        }
        Ok(port) => Some(port),
        Err(e) => {
            tracing::warn!("e2e bridge: invalid {PORT_ENV}={raw:?} ({e}); bridge disabled");
            None
        }
    }
}

/// Start the listener on a background task. Safe to call from app setup: when
/// either gate is off this returns without touching the network.
pub fn start<R: Runtime>(app: AppHandle<R>) {
    let Some(port) = bridge_port() else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        if let Err(e) = serve(app, port).await {
            tracing::error!("e2e bridge listener failed: {e}");
        }
    });
}

async fn serve<R: Runtime>(app: AppHandle<R>, port: u16) -> io::Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", port)).await?;
    tracing::info!("e2e bridge listening on 127.0.0.1:{port}");
    loop {
        let (stream, _) = listener.accept().await?;
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let result =
                tokio::time::timeout(REQUEST_TIMEOUT, handle_connection(stream, app)).await;
            if let Ok(Err(e)) = result {
                tracing::warn!("e2e bridge connection error: {e}");
            }
        });
    }
}

/// Minimal HTTP/1.1 request: one request per connection, body bounded by
/// `Content-Length`. The bridge is localhost-only and calls come from the test
/// runner, so a full HTTP stack would add a dependency for no benefit.
async fn handle_connection<R: Runtime>(mut stream: TcpStream, app: AppHandle<R>) -> io::Result<()> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
            break pos + 4;
        }
        if buf.len() > MAX_HEADER_BYTES {
            stream
                .write_all(&text_response(
                    "431 Request Header Fields Too Large",
                    "headers too large",
                ))
                .await?;
            return Ok(());
        }
    };

    let header = String::from_utf8_lossy(&buf[..header_end - 4]);
    if !origin_allowed(&header) {
        let body = "forbidden origin";
        let response = format!(
            "HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).await?;
        return Ok(());
    }
    let mut lines = header.split("\r\n");
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let path = parts.next().unwrap_or_default();
    let content_length = lines
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.trim()
                .eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().ok())?
        })
        .next()
        .unwrap_or(0);

    if method == "OPTIONS" && path == "/invoke" {
        stream
            .write_all(&http_response(
                "204 No Content",
                "text/plain; charset=utf-8",
                "",
            ))
            .await?;
        return Ok(());
    }
    if method != "POST" || path != "/invoke" {
        let status = if path == "/invoke" {
            "405 Method Not Allowed"
        } else {
            "404 Not Found"
        };
        stream
            .write_all(&text_response(status, "POST /invoke only"))
            .await?;
        return Ok(());
    }
    if content_length > MAX_BODY_BYTES {
        let body = error_body(&bridge_error(
            "bridge.body_too_large",
            vec![content_length.to_string()],
            None,
        ))
        .to_string();
        stream
            .write_all(&json_response("400 Bad Request", &body))
            .await?;
        return Ok(());
    }

    while buf.len() < header_end + content_length {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let body = &buf[header_end..header_end + content_length.min(buf.len() - header_end)];
    let response = match serde_json::from_slice::<InvokeRequest>(body) {
        Ok(request) => {
            let result = dispatch(&app, request).await;
            let (status, payload) = match result {
                Ok(value) => ("200 OK", value.to_string()),
                Err(error) => ("400 Bad Request", error_body(&error).to_string()),
            };
            json_response(status, &payload)
        }
        Err(e) => {
            let payload = error_body(&bridge_error(
                "bridge.invalid_request",
                vec![],
                Some(e.to_string()),
            ))
            .to_string();
            json_response("400 Bad Request", &payload)
        }
    };
    stream.write_all(&response).await?;
    Ok(())
}

/// JSON body of one bridge call. `args` defaults to `{}` so commands with no
/// parameters can be invoked with `{"cmd": "get_config"}`.
#[derive(Debug, Deserialize)]
pub struct InvokeRequest {
    pub cmd: String,
    #[serde(default = "empty_object")]
    pub args: Value,
}

fn empty_object() -> Value {
    Value::Object(Map::new())
}

fn bridge_error(code: &str, params: Vec<String>, message: Option<String>) -> CommandError {
    CommandError::Internal {
        code: code.to_string(),
        params,
        message,
    }
}

fn error_body(error: &CommandError) -> Value {
    serde_json::to_value(error)
        .unwrap_or_else(|_| json!({ "type": "internal", "code": "bridge.serialize_failed" }))
}

fn as_value<T: serde::Serialize>(value: T) -> Result<Value, CommandError> {
    serde_json::to_value(value)
        .map_err(|e| bridge_error("bridge.serialize_failed", vec![], Some(e.to_string())))
}

fn arg<T: DeserializeOwned>(args: &Value, name: &str) -> Result<T, CommandError> {
    let value = args
        .get(name)
        .ok_or_else(|| bridge_error("bridge.missing_argument", vec![name.to_string()], None))?;
    serde_json::from_value(value.clone()).map_err(|e| {
        bridge_error(
            "bridge.invalid_argument",
            vec![name.to_string()],
            Some(e.to_string()),
        )
    })
}

/// Dispatch one call to the production command function — no logic is
/// reimplemented here. A `match` (rather than a generic IPC router) keeps the
/// supported set explicit: adding a command to `invoke_handler!` must be a
/// deliberate choice, because the bridge is a test surface, not a public API.
pub async fn dispatch<R: Runtime>(
    app: &AppHandle<R>,
    request: InvokeRequest,
) -> Result<Value, CommandError> {
    let state = app.state::<AppState>();
    let args = request.args;
    match request.cmd.as_str() {
        "get_config" => as_value(crate::commands::get_config(state).await?),
        "update_config" => {
            // The real frontend sends `{ patch }`; accept the wrapped wire
            // shape first and the bare patch object as a convenience for
            // direct bridge callers.
            let patch_value = args.get("patch").unwrap_or(&args);
            let patch: UIConfigPatch =
                serde_json::from_value(patch_value.clone()).map_err(|e| {
                    bridge_error(
                        "bridge.invalid_argument",
                        vec!["patch".into()],
                        Some(e.to_string()),
                    )
                })?;
            crate::commands::update_config(app.clone(), state, patch).await?;
            Ok(Value::Null)
        }
        "get_available_engines" => as_value(crate::commands::get_available_engines(state).await?),
        "get_teratts_voices" => as_value(crate::commands::get_teratts_voices(state).await?),
        "get_gigaedge_voices" => as_value(crate::commands::get_gigaedge_voices(state).await?),
        "get_entries" => as_value(crate::commands::get_entries(state).await?),
        "get_model_status" => {
            let force = args.get("force").and_then(Value::as_bool).unwrap_or(false);
            as_value(crate::commands::get_model_status(state, force).await?)
        }
        "get_accent_status" => as_value(crate::commands::get_accent_status(state).await?),
        "download_teratts_bundle" => {
            crate::commands::download_teratts_bundle(state).await?;
            Ok(Value::Null)
        }
        "download_gigaedge_bundle" => {
            crate::commands::download_gigaedge_bundle(state).await?;
            Ok(Value::Null)
        }
        "download_silero_native_bundle" => {
            crate::commands::download_silero_native_bundle(state).await?;
            Ok(Value::Null)
        }
        "install_model_asset" => {
            let asset: String = arg(&args, "asset")?;
            crate::commands::install_model_asset(state, asset).await?;
            Ok(Value::Null)
        }
        "delete_model_asset" => {
            let asset: String = arg(&args, "asset")?;
            as_value(crate::commands::delete_model_asset(state, asset).await?)
        }
        "preview_normalize" => {
            let text: String = arg(&args, "text")?;
            as_value(crate::commands::preview_normalize(state, text).await?)
        }
        unknown => Err(bridge_error(
            "bridge.unknown_command",
            vec![unknown.to_string()],
            None,
        )),
    }
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|part| part == needle)
}

fn http_response(status: &str, content_type: &str, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n{CORS_HEADERS}Connection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

fn json_response(status: &str, body: &str) -> Vec<u8> {
    http_response(status, "application/json; charset=utf-8", body)
}

fn text_response(status: &str, body: &str) -> Vec<u8> {
    http_response(status, "text/plain; charset=utf-8", body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::schema::UIConfig;
    use crate::test_support::build_test_app;

    fn invocation(cmd: &str, args: Value) -> InvokeRequest {
        InvokeRequest {
            cmd: cmd.to_string(),
            args,
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn unknown_command_returns_typed_error() {
        let app = build_test_app();
        let error = dispatch(app.app.handle(), invocation("no_such_command", json!({})))
            .await
            .expect_err("an unknown command is an error");

        let wire = serde_json::to_value(&error).expect("CommandError serializes");
        assert_eq!(wire["type"], "internal");
        assert_eq!(wire["code"], "bridge.unknown_command");
        assert_eq!(wire["params"][0], "no_such_command");
    }

    /// The wire contract itself: one POST, one JSON body, typed error for an
    /// unknown command. Exercises the hand-written HTTP framing too.
    #[tokio::test(flavor = "multi_thread")]
    async fn http_invoke_returns_typed_error_body() {
        let app = build_test_app();
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("ephemeral bridge port");
        let addr = listener.local_addr().expect("bridge address");
        let handle = app.app.handle().clone();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("client connects");
            handle_connection(stream, handle)
                .await
                .expect("bridge serves");
        });

        let body = r#"{"cmd":"no_such_command","args":{}}"#;
        let request = format!(
            "POST /invoke HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let mut client = TcpStream::connect(addr).await.expect("connect to bridge");
        client
            .write_all(request.as_bytes())
            .await
            .expect("send invoke request");
        let mut response = String::new();
        client
            .read_to_string(&mut response)
            .await
            .expect("read invoke response");
        server.await.expect("bridge task completes");

        let (head, payload) = response.split_once("\r\n\r\n").expect("HTTP response");
        assert!(head.starts_with("HTTP/1.1 400 Bad Request"));
        assert!(
            head.to_ascii_lowercase()
                .contains("access-control-allow-origin: *")
        );
        let value: Value = serde_json::from_str(payload).expect("JSON body");
        assert_eq!(value["type"], "internal");
        assert_eq!(value["code"], "bridge.unknown_command");
    }

    /// Browser fetch with `content-type: application/json` preflights the
    /// cross-origin POST; without CORS the shim never reaches the bridge.
    #[tokio::test(flavor = "multi_thread")]
    async fn http_options_preflight_is_allowed() {
        let app = build_test_app();
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("ephemeral bridge port");
        let addr = listener.local_addr().expect("bridge address");
        let handle = app.app.handle().clone();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("client connects");
            handle_connection(stream, handle)
                .await
                .expect("bridge serves");
        });

        let request = "OPTIONS /invoke HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://127.0.0.1:1430\r\nAccess-Control-Request-Method: POST\r\nAccess-Control-Request-Headers: content-type\r\n\r\n";
        let mut client = TcpStream::connect(addr).await.expect("connect to bridge");
        client
            .write_all(request.as_bytes())
            .await
            .expect("send preflight");
        let mut response = String::new();
        client
            .read_to_string(&mut response)
            .await
            .expect("read preflight response");
        server.await.expect("bridge task completes");

        let (head, _) = response.split_once("\r\n\r\n").expect("HTTP response");
        assert!(head.starts_with("HTTP/1.1 204 No Content"));
        assert!(
            head.to_ascii_lowercase()
                .contains("access-control-allow-origin: *")
        );
        assert!(
            head.to_ascii_lowercase()
                .contains("access-control-allow-methods: post, options")
        );
    }

    /// A foreign web origin must not reach the loopback listener: a wildcard
    /// CORS header would otherwise let any visited page invoke real commands.
    #[tokio::test(flavor = "multi_thread")]
    async fn foreign_origin_is_rejected() {
        let app = build_test_app();
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("ephemeral bridge port");
        let addr = listener.local_addr().expect("bridge address");
        let handle = app.app.handle().clone();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("client connects");
            handle_connection(stream, handle)
                .await
                .expect("bridge serves");
        });

        let body = r#"{"cmd":"get_config","args":{}}"#;
        let request = format!(
            "POST /invoke HTTP/1.1\r\nHost: {addr}\r\nOrigin: https://evil.example\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        let mut client = TcpStream::connect(addr).await.expect("connect to bridge");
        client
            .write_all(request.as_bytes())
            .await
            .expect("send invoke request");
        let mut response = String::new();
        client
            .read_to_string(&mut response)
            .await
            .expect("read invoke response");
        server.await.expect("bridge task completes");

        let (head, _) = response.split_once("\r\n\r\n").expect("HTTP response");
        assert!(head.starts_with("HTTP/1.1 403 Forbidden"));
        assert!(
            !head
                .to_ascii_lowercase()
                .contains("access-control-allow-origin")
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn known_command_uses_the_isolated_data_dir() {
        let app = build_test_app();
        let data_dir = app.state().storage.data_dir().to_path_buf();

        let value = dispatch(app.app.handle(), invocation("get_config", json!({})))
            .await
            .expect("get_config reaches the real command");
        let config: UIConfig = serde_json::from_value(value).expect("real UIConfig JSON");
        assert_eq!(config.engine, "teratts");

        let updated = dispatch(
            app.app.handle(),
            invocation("update_config", json!({ "speech_rate": 1.5 })),
        )
        .await
        .expect("update_config reaches the real command");
        assert_eq!(updated, Value::Null);
        assert!(data_dir.join("config.json").exists());

        let value = dispatch(app.app.handle(), invocation("get_config", json!({})))
            .await
            .expect("get_config after update");
        let config: UIConfig = serde_json::from_value(value).expect("real UIConfig JSON");
        assert_eq!(config.speech_rate, 1.5);
        assert_eq!(
            app.state()
                .storage
                .load_config()
                .expect("config from the isolated dir")
                .speech_rate,
            1.5
        );
        // The real frontend wraps the patch in `{ patch }`; both shapes must
        // reach the same command and persist in the isolated dir.
        let updated = dispatch(
            app.app.handle(),
            invocation("update_config", json!({ "patch": { "speech_rate": 2.0 } })),
        )
        .await
        .expect("wrapped update_config reaches the real command");
        assert_eq!(updated, Value::Null);

        let value = dispatch(app.app.handle(), invocation("get_config", json!({})))
            .await
            .expect("get_config after wrapped update");
        let config: UIConfig = serde_json::from_value(value).expect("real UIConfig JSON");
        assert_eq!(config.speech_rate, 2.0);
    }

    /// `preview_normalize` takes the production `(state, text)` pair: the
    /// bridge reads `text` from args and returns the real result untouched.
    #[tokio::test(flavor = "multi_thread")]
    async fn preview_normalize_matches_the_production_signature() {
        let app = build_test_app();
        let value = dispatch(
            app.app.handle(),
            invocation("preview_normalize", json!({ "text": "Привет, мир" })),
        )
        .await
        .expect("preview_normalize reaches the real command");
        assert_eq!(value["normalized"], "Привет, мир");
        assert!(value.get("unreadable").is_some());

        let error = dispatch(app.app.handle(), invocation("preview_normalize", json!({})))
            .await
            .expect_err("missing text is a typed error");
        assert_eq!(
            serde_json::to_value(&error).expect("error serializes")["code"],
            "bridge.missing_argument"
        );
    }
}
