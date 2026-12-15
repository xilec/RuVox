//! Test-only HTTP bridge to the real Tauri commands (issue #454).
//!
//! The whole module is compiled out unless the `e2e-bridge` Cargo feature is
//! on, and `start` does nothing unless `RUVOX_E2E_BRIDGE_PORT` is set. A test
//! build of the app therefore carries no bridge symbols, and a release build
//! cannot expose the endpoint even if the variable leaks into its environment.

#![cfg(feature = "e2e-bridge")]

use std::collections::VecDeque;
use std::io;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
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

/// One backend event replayed to the harness. `seq` is process-wide and keeps
/// increasing even when older entries leave the bounded queue.
#[derive(Debug, Clone, Serialize)]
struct RecordedEvent {
    seq: u64,
    name: String,
    payload: Value,
}

#[derive(Default)]
struct EventQueue {
    last_seq: u64,
    events: VecDeque<RecordedEvent>,
}

static EVENT_QUEUE: OnceLock<Mutex<EventQueue>> = OnceLock::new();

fn event_queue() -> &'static Mutex<EventQueue> {
    EVENT_QUEUE.get_or_init(|| Mutex::new(EventQueue::default()))
}

const FORWARDED_EVENTS: [&str; 3] = [
    "bundle_download_started",
    "bundle_download_progress",
    "bundle_download_finished",
];
const MAX_QUEUED_EVENTS: usize = 4096;
const MAX_EVENTS_PER_POLL: usize = 256;

/// Called from the shared backend emitter (the call site is feature-gated).
/// Only bundle download events belong to the harness surface; the payload is
/// stored verbatim so the shim sees exactly what a real webview would.
pub fn record_event(name: &str, payload: &Value) {
    if !FORWARDED_EVENTS.contains(&name) {
        return;
    }
    let mut queue = event_queue().lock().unwrap_or_else(|e| e.into_inner());
    let seq = queue.last_seq + 1;
    queue.last_seq = seq;
    queue.events.push_back(RecordedEvent {
        seq,
        name: name.to_string(),
        payload: payload.clone(),
    });
    while queue.events.len() > MAX_QUEUED_EVENTS {
        queue.events.pop_front();
    }
}

#[derive(Debug, Deserialize)]
struct EventsRequest {
    #[serde(default)]
    cursor: u64,
}

/// Snapshot of events after `cursor`. `next_cursor` is the last returned seq,
/// so a truncated page can be resumed without skipping the remainder.
fn poll_events(cursor: u64) -> Value {
    let queue = event_queue().lock().unwrap_or_else(|e| e.into_inner());
    let events: Vec<&RecordedEvent> = queue
        .events
        .iter()
        .filter(|event| event.seq > cursor)
        .take(MAX_EVENTS_PER_POLL)
        .collect();
    let next_cursor = events.last().map_or(cursor, |event| event.seq);
    json!({ "events": events, "next_cursor": next_cursor })
}

fn events_response(body: &[u8]) -> Vec<u8> {
    match serde_json::from_slice::<EventsRequest>(body) {
        Ok(request) => json_response("200 OK", &poll_events(request.cursor).to_string()),
        Err(e) => json_response(
            "400 Bad Request",
            &error_body(&bridge_error(
                "bridge.invalid_request",
                vec![],
                Some(e.to_string()),
            ))
            .to_string(),
        ),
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

    // Owned: `buf` grows while reading the body, and `path` is used after
    // that read to route the request to /invoke or /events.
    let header = String::from_utf8_lossy(&buf[..header_end - 4]).into_owned();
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

    if method == "OPTIONS" && (path == "/invoke" || path == "/events") {
        stream
            .write_all(&http_response(
                "204 No Content",
                "text/plain; charset=utf-8",
                "",
            ))
            .await?;
        return Ok(());
    }
    let known_path = path == "/invoke" || path == "/events";
    if method != "POST" || !known_path {
        let status = if known_path {
            "405 Method Not Allowed"
        } else {
            "404 Not Found"
        };
        stream
            .write_all(&text_response(status, "POST /invoke or /events only"))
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
    let response = if path == "/events" {
        events_response(body)
    } else {
        match serde_json::from_slice::<InvokeRequest>(body) {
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

fn optional_arg<T: DeserializeOwned>(args: &Value, name: &str) -> Result<Option<T>, CommandError> {
    match args.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => serde_json::from_value(value.clone())
            .map(Some)
            .map_err(|e| {
                bridge_error(
                    "bridge.invalid_argument",
                    vec![name.to_string()],
                    Some(e.to_string()),
                )
            }),
    }
}

/// Frontend IPC uses camelCase argument names; a runner may use the Rust
/// names. Accept both so the bridge mirrors the real command wire contract.
fn aliased_arg<T: DeserializeOwned>(
    args: &Value,
    names: &[&str],
) -> Result<Option<T>, CommandError> {
    for name in names {
        if let Some(value) = args.get(*name) {
            return match value {
                Value::Null => Ok(None),
                _ => serde_json::from_value(value.clone())
                    .map(Some)
                    .map_err(|e| {
                        bridge_error(
                            "bridge.invalid_argument",
                            vec![(*name).to_string()],
                            Some(e.to_string()),
                        )
                    }),
            };
        }
    }
    Ok(None)
}

/// Required boolean argument (first alias found). Missing/null means false;
/// a present non-boolean value is a typed error, not a silent `false`.
fn bool_arg(args: &Value, names: &[&str]) -> Result<bool, CommandError> {
    for name in names {
        let Some(value) = args.get(*name) else {
            continue;
        };
        return match value {
            Value::Null => Ok(false),
            Value::Bool(value) => Ok(*value),
            _ => Err(bridge_error(
                "bridge.invalid_argument",
                vec![(*name).to_string()],
                Some("expected boolean".into()),
            )),
        };
    }
    Ok(false)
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
            let force = bool_arg(&args, &["force"])?;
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
        "add_text_entry" => {
            let text: String = arg(&args, "text")?;
            let play_when_ready = bool_arg(&args, &["playWhenReady", "play_when_ready"])?;
            let format: Option<crate::storage::schema::TextFormat> = optional_arg(&args, "format")?;
            let html_source: Option<String> = aliased_arg(&args, &["htmlSource", "html_source"])?;
            let source: Option<crate::storage::schema::EntrySource> =
                optional_arg(&args, "source")?;
            let source_path: Option<String> = aliased_arg(&args, &["sourcePath", "source_path"])?;
            let id = crate::commands::add_text_entry(
                app.clone(),
                state,
                text,
                play_when_ready,
                format,
                html_source,
                source,
                source_path,
            )
            .await?;
            as_value(id)
        }
        "add_clipboard_entry" => {
            let play_when_ready = bool_arg(&args, &["playWhenReady", "play_when_ready"])?;
            as_value(
                crate::commands::add_clipboard_entry(app.clone(), state, play_when_ready).await?,
            )
        }
        "get_entry" => {
            let id: String = arg(&args, "id")?;
            as_value(crate::commands::get_entry(state, id).await?)
        }
        "delete_entry" => {
            let id: String = arg(&args, "id")?;
            crate::commands::delete_entry(state, id).await?;
            Ok(Value::Null)
        }
        "set_entry_title" => {
            let id: String = arg(&args, "id")?;
            let title: Option<String> = optional_arg(&args, "title")?;
            crate::commands::set_entry_title(app.clone(), state, id, title).await?;
            Ok(Value::Null)
        }
        "set_entry_note" => {
            let id: String = arg(&args, "id")?;
            let note: Option<String> = optional_arg(&args, "note")?;
            crate::commands::set_entry_note(app.clone(), state, id, note).await?;
            Ok(Value::Null)
        }
        "set_entry_display_mode" => {
            let id: String = arg(&args, "id")?;
            let mode: crate::storage::schema::DisplayMode =
                aliased_arg(&args, &["displayMode", "display_mode"])?.ok_or_else(|| {
                    bridge_error("bridge.missing_argument", vec!["displayMode".into()], None)
                })?;
            crate::commands::set_entry_display_mode(app.clone(), state, id, mode).await?;
            Ok(Value::Null)
        }
        "play_entry" => {
            let id: String = arg(&args, "id")?;
            crate::commands::play_entry(state, id).await?;
            Ok(Value::Null)
        }
        "pause_playback" => {
            crate::commands::pause_playback(state).await?;
            Ok(Value::Null)
        }
        "resume_playback" => {
            crate::commands::resume_playback(state).await?;
            Ok(Value::Null)
        }
        "stop_playback" => {
            crate::commands::stop_playback(state).await?;
            Ok(Value::Null)
        }
        "seek_to" => {
            let position_sec: f64 = aliased_arg(&args, &["positionSec", "position_sec"])?
                .ok_or_else(|| {
                    bridge_error("bridge.missing_argument", vec!["positionSec".into()], None)
                })?;
            crate::commands::seek_to(state, position_sec).await?;
            Ok(Value::Null)
        }
        "set_speed" => {
            let speed: f32 = arg(&args, "speed")?;
            crate::commands::set_speed(state, speed).await?;
            Ok(Value::Null)
        }
        "set_volume" => {
            let volume: f32 = arg(&args, "volume")?;
            crate::commands::set_volume(state, volume).await?;
            Ok(Value::Null)
        }
        "get_timestamps" => {
            let id: String = arg(&args, "id")?;
            as_value(crate::commands::get_timestamps(state, id).await?)
        }
        "get_dictionaries" => as_value(crate::commands::get_dictionaries(state).await?),
        "save_dictionary" => {
            let scope: String = arg(&args, "scope")?;
            let entries: Vec<crate::dictionary::DictionaryEntry> = arg(&args, "entries")?;
            crate::commands::save_dictionary(state, scope, entries).await?;
            Ok(Value::Null)
        }
        "read_text_file" => {
            let path: String = arg(&args, "path")?;
            let encoding: Option<String> = optional_arg(&args, "encoding")?;
            as_value(crate::commands::read_text_file(path, encoding).await?)
        }
        "fetch_url_text" => {
            let url: String = arg(&args, "url")?;
            as_value(crate::commands::fetch_url_text(url).await?)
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
        assert_eq!(wire["params"][0], "no_such_command");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn bridge_accepts_snake_case_display_mode_alias() {
        let app = build_test_app();
        let created = dispatch(
            app.app.handle(),
            invocation(
                "add_text_entry",
                json!({ "text": "режим", "playWhenReady": false }),
            ),
        )
        .await
        .expect("entry created");
        let id: String = serde_json::from_value(created).expect("entry id");
        dispatch(
            app.app.handle(),
            invocation(
                "set_entry_display_mode",
                json!({ "id": id, "display_mode": "plain" }),
            ),
        )
        .await
        .expect("snake_case display mode reaches the command");
        let entry = dispatch(
            app.app.handle(),
            invocation("get_entry", json!({ "id": id })),
        )
        .await
        .expect("entry fetched");
        assert_eq!(entry["display_mode"], "plain");

        dispatch(
            app.app.handle(),
            invocation(
                "set_entry_display_mode",
                json!({ "id": id, "displayMode": "rendered" }),
            ),
        )
        .await
        .expect("camelCase display mode reaches the command");
        let entry = dispatch(
            app.app.handle(),
            invocation("get_entry", json!({ "id": id })),
        )
        .await
        .expect("entry fetched after camelCase mode");
        assert_eq!(entry["display_mode"], "rendered");
    }

    #[test]
    fn bool_arguments_default_to_false_when_absent_or_null() {
        let absent = json!({ "text": "без флага" });
        assert!(!bool_arg(&absent, &["playWhenReady"]).expect("absent bool is false"));
        let null = json!({ "playWhenReady": null });
        assert!(!bool_arg(&null, &["playWhenReady"]).expect("null bool is false"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn bool_arguments_reject_wrong_types_instead_of_defaulting_false() {
        let app = build_test_app();
        let error = dispatch(
            app.app.handle(),
            invocation(
                "add_text_entry",
                json!({ "text": "ошибка типа", "playWhenReady": "yes" }),
            ),
        )
        .await
        .expect_err("wrong bool type must fail");
        let wire = serde_json::to_value(&error).expect("CommandError serializes");
        assert_eq!(wire["code"], "bridge.invalid_argument");
        assert_eq!(wire["params"][0], "playWhenReady");
        assert_eq!(wire["message"], "expected boolean");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn production_emitter_records_events_for_the_bridge() {
        let _guard = TEST_LOCK.lock().await;
        reset_events();
        let app = build_test_app();
        let emitter = crate::event_emitter(app.app.handle().clone());
        emitter(
            "bundle_download_started",
            json!({ "engine": "emitter-test" }),
        );

        let poll = poll_events(0);
        let recorded = replayed(&poll);
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0]["name"], "bundle_download_started");
        assert_eq!(recorded[0]["payload"]["engine"], "emitter-test");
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

    /// The wider command set used by the use-case scenarios still dispatches
    /// to the production handlers, with the frontend's camelCase wire names.
    #[tokio::test(flavor = "multi_thread")]
    async fn queue_and_dictionary_commands_use_the_real_handlers() {
        let app = build_test_app();

        let created = dispatch(
            app.app.handle(),
            invocation(
                "add_text_entry",
                json!({
                    "text": "Введение в тест",
                    "playWhenReady": false,
                    "format": "plain",
                    "htmlSource": null,
                    "source": "clipboard",
                    "sourcePath": null,
                }),
            ),
        )
        .await
        .expect("add_text_entry reaches the real ingestion command");
        let id: String = serde_json::from_value(created).expect("entry id is a string");

        let entries = dispatch(app.app.handle(), invocation("get_entries", json!({})))
            .await
            .expect("get_entries reaches the real command");
        assert_eq!(entries[0]["original_text"], "Введение в тест");
        assert_eq!(entries[0]["source"], "clipboard");

        dispatch(
            app.app.handle(),
            invocation("set_entry_title", json!({ "id": id, "title": "Заголовок" })),
        )
        .await
        .expect("set_entry_title reaches the real command");
        let entry = dispatch(
            app.app.handle(),
            invocation("get_entry", json!({ "id": id })),
        )
        .await
        .expect("get_entry reaches the real command");
        assert_eq!(entry["title"], "Заголовок");

        dispatch(
            app.app.handle(),
            invocation(
                "save_dictionary",
                json!({
                    "scope": "global",
                    "entries": [{ "from": "IPv6", "to": "айпи ви шесть", "forms": [] }],
                }),
            ),
        )
        .await
        .expect("save_dictionary reaches the real command");
        let dictionaries = dispatch(app.app.handle(), invocation("get_dictionaries", json!({})))
            .await
            .expect("get_dictionaries reaches the real command");
        let global = dictionaries
            .as_array()
            .expect("dictionary collections")
            .iter()
            .find(|collection| collection["scope"] == "global")
            .expect("global dictionary");
        assert_eq!(global["entries"][0]["from"], "IPv6");
        assert!(
            app.state()
                .storage
                .data_dir()
                .join("user_dictionary.toml")
                .exists()
        );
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

    static TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    fn reset_events() {
        let mut queue = event_queue().lock().unwrap_or_else(|e| e.into_inner());
        queue.events.clear();
        queue.last_seq = 0;
    }

    fn replayed(value: &Value) -> &Vec<Value> {
        value["events"].as_array().expect("events array")
    }

    async fn send_request(addr: std::net::SocketAddr, request: &str) -> String {
        let mut client = TcpStream::connect(addr).await.expect("connect to bridge");
        client
            .write_all(request.as_bytes())
            .await
            .expect("send request");
        let mut response = String::new();
        client
            .read_to_string(&mut response)
            .await
            .expect("read response");
        response
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn bundle_events_are_queued_in_order_with_original_payloads() {
        let _guard = TEST_LOCK.lock().await;
        reset_events();

        record_event(
            "bundle_download_started",
            &json!({ "engine": "order-test" }),
        );
        record_event(
            "bundle_download_progress",
            &json!({
                "engine": "order-test",
                "file": "model.onnx",
                "file_idx": 0,
                "total_files": 2,
                "downloaded_bytes": 262144,
                "total_bytes": 1048576
            }),
        );
        record_event(
            "bundle_download_finished",
            &json!({ "engine": "order-test", "ok": true }),
        );

        let poll = poll_events(0);
        let recorded = replayed(&poll);
        assert_eq!(recorded.len(), 3);
        assert_eq!(recorded[0]["seq"], 1);
        assert_eq!(recorded[0]["name"], "bundle_download_started");
        assert_eq!(recorded[0]["payload"]["engine"], "order-test");
        assert_eq!(recorded[1]["seq"], 2);
        assert_eq!(recorded[1]["name"], "bundle_download_progress");
        assert_eq!(recorded[1]["payload"]["downloaded_bytes"], 262144);
        assert_eq!(recorded[2]["seq"], 3);
        assert_eq!(recorded[2]["name"], "bundle_download_finished");
        assert!(
            recorded[2]["payload"]["ok"]
                .as_bool()
                .expect("boolean ok flag")
        );
        assert_eq!(poll["next_cursor"], 3);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn cursor_poll_returns_only_newer_events_and_idle_keeps_it() {
        let _guard = TEST_LOCK.lock().await;
        reset_events();
        for step in 1..=3 {
            record_event(
                "bundle_download_progress",
                &json!({ "engine": "cursor-test", "step": step }),
            );
        }

        let poll = poll_events(1);
        assert_eq!(replayed(&poll).len(), 2);
        assert_eq!(replayed(&poll)[0]["seq"], 2);
        assert_eq!(replayed(&poll)[1]["seq"], 3);
        assert_eq!(poll["next_cursor"], 3);

        let idle = poll_events(3);
        assert!(replayed(&idle).is_empty());
        assert_eq!(idle["next_cursor"], 3);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn large_replay_is_paged_without_skipping_events() {
        let _guard = TEST_LOCK.lock().await;
        reset_events();
        for step in 0..260 {
            record_event(
                "bundle_download_progress",
                &json!({ "engine": "page-test", "step": step }),
            );
        }

        let first = poll_events(0);
        assert_eq!(replayed(&first).len(), 256);
        assert_eq!(first["next_cursor"], 256);
        let cursor = first["next_cursor"].as_u64().expect("numeric cursor");
        let second = poll_events(cursor);
        assert_eq!(replayed(&second).len(), 4);
        assert_eq!(replayed(&second)[0]["seq"], 257);
        assert_eq!(replayed(&second)[3]["seq"], 260);
        assert_eq!(second["next_cursor"], 260);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn overflow_drops_oldest_events() {
        let _guard = TEST_LOCK.lock().await;
        reset_events();
        for step in 0..MAX_QUEUED_EVENTS + 5 {
            record_event(
                "bundle_download_progress",
                &json!({ "engine": "overflow-test", "step": step }),
            );
        }

        let queue = event_queue().lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(queue.events.len(), MAX_QUEUED_EVENTS);
        assert_eq!(queue.events.front().expect("oldest event").seq, 6);
        assert_eq!(
            queue.events.back().expect("newest event").seq,
            (MAX_QUEUED_EVENTS + 5) as u64
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn unrelated_backend_events_are_not_forwarded() {
        let _guard = TEST_LOCK.lock().await;
        reset_events();
        record_event("model_loading", &json!({ "engine": "teratts" }));
        record_event("entry_updated", &json!({ "id": "entry-1" }));

        let poll = poll_events(0);
        assert!(replayed(&poll).is_empty());
        assert_eq!(poll["next_cursor"], 0);
    }

    /// The wire contract the harness shim polls: POST /events with a cursor
    /// returns JSON with unchanged event payloads and a resumable cursor.
    #[tokio::test(flavor = "multi_thread")]
    async fn http_events_returns_json_snapshot() {
        let _guard = TEST_LOCK.lock().await;
        reset_events();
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

        let before = 0u64;
        record_event(
            "bundle_download_progress",
            &json!({
                "engine": "http-poll",
                "file": "weights.onnx",
                "file_idx": 0,
                "total_files": 1,
                "downloaded_bytes": 1024,
                "total_bytes": 2048
            }),
        );
        let body = format!(r#"{{"cursor":{before}}}"#);
        let request = format!(
            "POST /events HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let response = send_request(addr, &request).await;
        server.await.expect("bridge task completes");

        let (head, payload) = response.split_once("\r\n\r\n").expect("HTTP response");
        assert!(head.starts_with("HTTP/1.1 200 OK"));
        assert!(
            head.to_ascii_lowercase()
                .contains("access-control-allow-origin: *")
        );
        let value: Value = serde_json::from_str(payload).expect("JSON body");
        let matches: Vec<&Value> = replayed(&value)
            .iter()
            .filter(|event| event["payload"]["engine"] == "http-poll")
            .collect();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0]["name"], "bundle_download_progress");
        assert_eq!(matches[0]["payload"]["total_bytes"], 2048);
        assert!(matches[0]["seq"].as_u64().expect("numeric seq") > before);
        assert!(value["next_cursor"].as_u64().expect("numeric cursor") > before);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn http_events_preflight_and_origin_policy() {
        let _guard = TEST_LOCK.lock().await;
        let app = build_test_app();
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .expect("ephemeral bridge port");
        let addr = listener.local_addr().expect("bridge address");
        let handle = app.app.handle().clone();
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (stream, _) = listener.accept().await.expect("client connects");
                handle_connection(stream, handle.clone())
                    .await
                    .expect("bridge serves");
            }
        });

        let preflight = send_request(
            addr,
            "OPTIONS /events HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: http://127.0.0.1:1433\r\nAccess-Control-Request-Method: POST\r\nAccess-Control-Request-Headers: content-type\r\n\r\n",
        )
        .await;
        let (head, _) = preflight.split_once("\r\n\r\n").expect("HTTP response");
        assert!(head.starts_with("HTTP/1.1 204 No Content"));
        assert!(
            head.to_ascii_lowercase()
                .contains("access-control-allow-methods: post, options")
        );

        let body = r#"{"cursor":0}"#;
        let foreign = send_request(
            addr,
            &format!(
                "POST /events HTTP/1.1\r\nHost: 127.0.0.1\r\nOrigin: https://evil.example\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            ),
        )
        .await;
        server.await.expect("bridge task completes");
        let (head, _) = foreign.split_once("\r\n\r\n").expect("HTTP response");
        assert!(head.starts_with("HTTP/1.1 403 Forbidden"));
    }
}
