//! TTS subprocess manager.
//!
//! Manages a long-lived `uv run python -m ttsd` child process. All requests are
//! serialized through an `mpsc` channel and handled by a single driver task, which
//! matches ttsd's own single-threaded design.
//!
//! # Auto-restart
//! `TtsSubprocess` itself is single-shot — it does not respawn on crash; the
//! driver task exits when the subprocess dies and subsequent calls return
//! [`TtsError::Died`]. Crash recovery is layered on top in [`supervisor`].

pub mod availability;
pub mod bundle_download;
pub mod engine;
pub mod gigaedge;
pub mod model_lifecycle;
pub mod piper;
pub mod profiles;
pub mod progress;
pub mod ruaccent;
pub mod silero;
pub mod silero_native;
pub mod supervisor;
pub mod switcher;
pub mod teratts;

pub use availability::{AvailableEngines, EngineAvailability};
pub use engine::{EngineKind, SharedEngine, TtsEngine};
pub use gigaedge::GigaEdgeEngine;
pub use piper::PiperEngine;
pub use progress::{ProgressSink, SynthesisStage};
pub use silero_native::SileroNativeEngine;
pub use supervisor::TtsSupervisor;
pub use switcher::{EngineDirs, EngineSwitcher};
pub use teratts::TeraTtsEngine;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::timeout;
use tracing::{info, warn};

// ---------------------------------------------------------------------------
// Error type
// ---------------------------------------------------------------------------

/// Errors returned by [`TtsSubprocess`].
#[derive(Debug, Error)]
pub enum TtsError {
    /// Failed to spawn the ttsd subprocess.
    #[error("failed to spawn ttsd subprocess: {0}")]
    Spawn(#[source] std::io::Error),

    /// I/O error while communicating with the subprocess over stdin/stdout.
    #[error("IPC I/O error: {0}")]
    Ipc(#[source] std::io::Error),

    /// JSON serialization/deserialization error.
    #[error("IPC JSON error: {0}")]
    Json(#[source] serde_json::Error),

    /// ttsd returned an error response (`ok: false`).
    #[error("ttsd error [{code}]: {message}")]
    Ttsd { code: String, message: String },

    /// The subprocess has exited unexpectedly.
    #[error("ttsd subprocess has exited")]
    Died,

    /// Request did not complete within the allowed time.
    #[error("ttsd request timed out")]
    Timeout,
}

// ---------------------------------------------------------------------------
// Protocol types — requests
// ---------------------------------------------------------------------------

/// Requests sent to the ttsd subprocess over stdin (NDJSON).
///
/// Strings and the char_mapping slice are wrapped in `Arc` so the supervisor's
/// retry loop can pass them through cheaply (atomic refcount bump) instead of
/// memcpy-cloning on every attempt. Serde serializes `Arc<str>` / `Arc<[T]>`
/// transparently as `&str` / `&[T]`.
#[derive(Debug, Serialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum TtsRequest {
    Warmup,
    Synthesize {
        text: Arc<str>,
        speaker: Arc<str>,
        sample_rate: u32,
        out_wav: Arc<str>,
        /// Optional char mapping from the Rust pipeline for precise `original_pos` mapping.
        #[serde(skip_serializing_if = "Option::is_none")]
        char_mapping: Option<Arc<[CharMappingEntry]>>,
        /// Per-chunk char limit from the engine's declared chunk bound. Omitted
        /// the sidecar's own default, so an older ttsd still works.
        #[serde(skip_serializing_if = "Option::is_none")]
        chunk_limit: Option<u32>,
    },
    Shutdown,
}

/// One entry in the optional `char_mapping` array sent with a synthesize request.
/// Field names match the Python pydantic model in `ttsd/ttsd/protocol.py`.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CharMappingEntry {
    pub norm_start: usize,
    pub norm_end: usize,
    pub orig_start: usize,
    pub orig_end: usize,
}

/// Find the span(s) covering `[norm_start, norm_end)` and return the smallest
/// interval in original-text coordinates that contains them. Mirrors the
/// `_map_via_spans` helper in `ttsd/timestamps.py`.
///
/// Shared by every engine that maps normalized-text char offsets back to
/// original-text offsets (Piper timestamps, Silero Native word timestamps) —
/// it is not Piper-specific.
pub(crate) fn map_via_spans(
    spans: &[CharMappingEntry],
    norm_start: usize,
    norm_end: usize,
) -> (usize, usize) {
    let mut best_start: Option<usize> = None;
    let mut best_end: Option<usize> = None;

    for span in spans {
        if span.norm_end <= norm_start {
            continue;
        }
        if span.norm_start >= norm_end {
            break;
        }
        match best_start {
            None => best_start = Some(span.orig_start),
            Some(s) if span.orig_start < s => best_start = Some(span.orig_start),
            _ => {}
        }
        match best_end {
            None => best_end = Some(span.orig_end),
            Some(e) if span.orig_end > e => best_end = Some(span.orig_end),
            _ => {}
        }
    }

    match (best_start, best_end) {
        (Some(s), Some(e)) => (s, e),
        _ => (norm_start, norm_end),
    }
}

// ---------------------------------------------------------------------------
// Protocol types — responses
// ---------------------------------------------------------------------------

/// Untagged union that covers both success (`ok: true`) and failure (`ok: false`)
/// responses from ttsd. Deserialized from a single JSON line.
///
/// The custom impl checks the `ok` field first to avoid ambiguity in the untagged
/// representation: `OkPayload` uses `flatten` and would otherwise swallow error
/// objects too.
#[derive(Debug)]
pub enum TtsResponse {
    Ok(OkPayload),
    Err(ErrPayload),
}

impl<'de> Deserialize<'de> for TtsResponse {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(deserializer)?;
        let ok = v
            .get("ok")
            .and_then(Value::as_bool)
            .ok_or_else(|| serde::de::Error::missing_field("ok"))?;
        if ok {
            let payload = OkPayload::deserialize(v).map_err(serde::de::Error::custom)?;
            Ok(TtsResponse::Ok(payload))
        } else {
            let payload = ErrPayload::deserialize(v).map_err(serde::de::Error::custom)?;
            Ok(TtsResponse::Err(payload))
        }
    }
}

/// A successful ttsd response. Command-specific fields are collected into `extra`.
#[derive(Debug, Deserialize)]
pub struct OkPayload {
    #[allow(dead_code)]
    pub ok: bool,
    #[serde(flatten)]
    pub extra: Value,
}

/// A failed ttsd response.
#[derive(Debug, Deserialize)]
pub struct ErrPayload {
    #[allow(dead_code)]
    pub ok: bool,
    pub error: String,
    pub message: String,
}

// ---------------------------------------------------------------------------
// Synthesize output
// ---------------------------------------------------------------------------

/// Word-level timestamp returned by a successful synthesize request.
#[derive(Debug, Deserialize, Clone)]
pub struct WordTimestamp {
    pub word: String,
    pub start: f64,
    pub end: f64,
    /// `[start, end]` char offsets in the original (pre-normalization) text.
    pub original_pos: (usize, usize),
}

/// What the engine left at the staged WAV path, and how the command must
/// publish it. Engines that write only a WAV use the default (`NeedsEncode`);
/// an engine that encoded the audio while synthesizing reports `Encoded` with
/// the path of its complete `.opus.part`, or `WavFallback` when its encode
/// failed and the staged WAV is the recording.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioOutcome {
    #[default]
    NeedsEncode,
    Encoded(PathBuf),
    WavFallback,
}

/// Structured output of a successful synthesize call.
#[derive(Debug, Default, Deserialize)]
pub struct SynthesizeOutput {
    pub timestamps: Vec<WordTimestamp>,
    pub duration_sec: f64,
    #[serde(default)]
    pub audio: AudioOutcome,
}

// ---------------------------------------------------------------------------
// Model identity
// ---------------------------------------------------------------------------

/// Identity of the loaded model/voice, reported by an engine via
/// [`TtsEngine::model_info`](engine::TtsEngine::model_info). A `None` checksum
/// means the engine cannot produce one cheaply — absence is honest, never a
/// guessed value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelInfo {
    /// e.g. the silero-native bundle `model_id` or the Piper voice model
    /// file name (`ru_RU-ruslan-medium.onnx`).
    pub name: String,
    pub sha256: Option<String>,
    /// Installed bundle version when the engine has one.
    pub bundle_version: Option<String>,
    /// Stable model id from the bundle manifest.
    pub model_id: Option<String>,
    /// Upstream revision recorded by the bundle manifest.
    pub upstream_revision: Option<String>,
}

// ---------------------------------------------------------------------------
// Internal driver message
// ---------------------------------------------------------------------------

/// A request sent through the mpsc channel to the driver task.
struct DriverRequest {
    payload: TtsRequest,
    reply: oneshot::Sender<Result<TtsResponse, TtsError>>,
}

// ---------------------------------------------------------------------------
// TtsSubprocess
// ---------------------------------------------------------------------------

/// Handle to the ttsd subprocess manager.
///
/// All calls are async and execute one at a time (Silero is not thread-safe).
/// The underlying driver task owns the subprocess and serializes all I/O.
/// The chunk limit the sidecar must split at: the sidecar profile owns the
/// number, and the Python constant is only the default for callers without a
/// profile.
fn silero_chunk_limit() -> Option<u32> {
    silero::profile::CHUNK
        .char_limit()
        .map(|limit| limit as u32)
}

pub struct TtsSubprocess {
    sender: mpsc::Sender<DriverRequest>,
    /// Kill signal for the driver task (see [`TtsSubprocess::kill_now`]).
    kill_tx: watch::Sender<bool>,
}

impl TtsSubprocess {
    /// Spawn the ttsd subprocess from a fully-built [`Command`] and start the
    /// driver task. Stdin/stdout/stderr are forced to `piped` and
    /// `kill_on_drop` is set, regardless of what the caller configured.
    ///
    /// `pub(super)` because all production callers go through
    /// [`supervisor::TtsSupervisor`], which owns the command factory and
    /// respawn policy. Tests reach the subprocess via the supervisor too.
    pub(super) fn spawn(mut cmd: Command) -> Result<Self, TtsError> {
        cmd.stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);

        let child = cmd.spawn().map_err(TtsError::Spawn)?;

        let (tx, rx) = mpsc::channel::<DriverRequest>(1);
        let (kill_tx, kill_rx) = watch::channel(false);
        tokio::spawn(driver_task(child, rx, kill_rx));

        Ok(Self {
            sender: tx,
            kill_tx,
        })
    }

    /// Forcibly terminate the ttsd subprocess (SIGKILL), even mid-request.
    ///
    /// The driver task kills the child and exits, so in-flight and queued
    /// requests on this handle fail with [`TtsError::Died`] and the
    /// supervisor's retry loop respawns transparently. No-op when the driver
    /// is already gone (i.e. the process is already dead). Used by
    /// [`supervisor::TtsSupervisor::kill_current`] for synthesis cancellation.
    pub fn kill_now(&self) {
        // Errors only when the driver (and its receiver) is already gone —
        // the process is dead then, which is what the caller wants anyway.
        let _ = self.kill_tx.send(true);
    }

    /// Send a raw request and wait for the response.
    async fn send(&self, req: TtsRequest) -> Result<TtsResponse, TtsError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.sender
            .send(DriverRequest {
                payload: req,
                reply: reply_tx,
            })
            .await
            .map_err(|_| TtsError::Died)?;

        reply_rx.await.map_err(|_| TtsError::Died)?
    }

    /// Load the Silero model. Must be called once before `synthesize`.
    pub async fn warmup(&self) -> Result<(), TtsError> {
        let resp = self.send(TtsRequest::Warmup).await?;
        match resp {
            TtsResponse::Ok(_) => Ok(()),
            TtsResponse::Err(e) => Err(TtsError::Ttsd {
                code: e.error,
                message: e.message,
            }),
        }
    }

    /// Synthesize `text` and write the WAV file to `out_wav`.
    ///
    /// Timeout: 5 minutes. Returns timestamps and duration from ttsd.
    pub async fn synthesize(
        &self,
        text: Arc<str>,
        speaker: Arc<str>,
        sample_rate: u32,
        out_wav: Arc<str>,
        char_mapping: Option<Arc<[CharMappingEntry]>>,
    ) -> Result<SynthesizeOutput, TtsError> {
        const SYNTHESIZE_TIMEOUT: Duration = Duration::from_secs(5 * 60);

        let req = TtsRequest::Synthesize {
            text,
            speaker,
            sample_rate,
            out_wav,
            char_mapping,
            chunk_limit: silero_chunk_limit(),
        };
        let resp = timeout(SYNTHESIZE_TIMEOUT, self.send(req))
            .await
            .map_err(|_| TtsError::Timeout)??;

        match resp {
            TtsResponse::Ok(ok) => {
                let output: SynthesizeOutput =
                    serde_json::from_value(ok.extra).map_err(TtsError::Json)?;
                Ok(output)
            }
            TtsResponse::Err(e) => Err(TtsError::Ttsd {
                code: e.error,
                message: e.message,
            }),
        }
    }

    /// Request graceful shutdown.
    ///
    /// Waits up to 5 s for the ttsd response. If the subprocess does not exit
    /// cleanly within that window, the driver task escalates in stages:
    /// SIGTERM, a 2 s grace, then SIGKILL (see `driver_task`).
    pub async fn shutdown(&self) -> Result<(), TtsError> {
        const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);
        let resp = timeout(SHUTDOWN_TIMEOUT, self.send(TtsRequest::Shutdown))
            .await
            .map_err(|_| TtsError::Timeout)??;
        match resp {
            TtsResponse::Ok(_) => Ok(()),
            TtsResponse::Err(e) => Err(TtsError::Ttsd {
                code: e.error,
                message: e.message,
            }),
        }
    }
}

// ---------------------------------------------------------------------------
// Driver task
// ---------------------------------------------------------------------------

/// Owns the subprocess and its stdin/stdout. Serializes all requests one at a time.
///
/// The task exits — making queued and future senders observe [`TtsError::Died`]
/// so the supervisor can respawn — when:
/// - all senders are dropped (normal teardown),
/// - the child exits (observed via `child.wait()` between requests, or via a
///   stdout EOF mid-request), or
/// - a kill is requested through `kill_rx` ([`TtsSubprocess::kill_now`]),
///   which SIGKILLs the child even while a request is in flight.
async fn driver_task(
    mut child: Child,
    mut rx: mpsc::Receiver<DriverRequest>,
    mut kill_rx: watch::Receiver<bool>,
) {
    // stdin is held in an Option so it can be dropped (closing the pipe / sending EOF)
    // before we wait on the child during graceful shutdown.
    let mut stdin = Some(child.stdin.take().expect("stdin was piped"));
    let stdout = child.stdout.take().expect("stdout was piped");
    let stderr = child.stderr.take().expect("stderr was piped");

    // Forward stderr lines to tracing asynchronously.
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            info!(target: "ttsd", "{}", line);
        }
    });

    let mut stdout_lines = BufReader::new(stdout).lines();

    loop {
        let req = tokio::select! {
            req = rx.recv() => match req {
                Some(req) => req,
                None => return,
            },
            // Kill requested while idle: SIGKILL the child and exit.
            _ = kill_rx.changed() => {
                info!(target: "ttsd", "kill requested — terminating subprocess");
                let _ = child.start_kill();
                let _ = child.wait().await;
                return;
            }
            // Child exited between requests (no in-flight request to observe
            // the EOF). Exit so the next request fails fast with Died instead
            // of an unretryable stdin write error.
            status = child.wait() => {
                match status {
                    Ok(status) => info!(target: "ttsd", "subprocess exited: {status}"),
                    Err(e) => warn!(target: "ttsd", "wait() failed: {e}"),
                }
                return;
            }
        };

        let is_shutdown = matches!(&req.payload, TtsRequest::Shutdown);
        let result = match stdin.as_mut() {
            Some(s) => tokio::select! {
                res = handle_one_request(s, &mut stdout_lines, req.payload) => res,
                // Kill requested mid-request: SIGKILL the child, fail the
                // in-flight request with Died (the supervisor retries other
                // entries' requests against a respawned process), and exit.
                _ = kill_rx.changed() => {
                    info!(target: "ttsd", "kill requested mid-request — terminating subprocess");
                    let _ = child.start_kill();
                    let _ = child.wait().await;
                    let _ = req.reply.send(Err(TtsError::Died));
                    return;
                }
            },
            None => Err(TtsError::Died),
        };
        let died = matches!(result, Err(TtsError::Died));
        let _ = req.reply.send(result);

        if is_shutdown {
            // Drop stdin → ttsd reads EOF and can exit cleanly.
            drop(stdin.take());
            match timeout(Duration::from_secs(5), child.wait()).await {
                Ok(Ok(status)) => {
                    info!(target: "ttsd", "exited cleanly: {status}");
                }
                Ok(Err(e)) => {
                    warn!(target: "ttsd", "wait() failed: {e}");
                }
                Err(_) => {
                    warn!(target: "ttsd", "did not exit within 5 s, escalating");
                    force_kill(&mut child).await;
                }
            }
            return;
        }

        if died {
            // stdout hit EOF — the child is gone. Exit so queued and future
            // senders observe Died and the supervisor respawns.
            info!(target: "ttsd", "subprocess died mid-request — driver exiting");
            return;
        }
    }
}

/// Forcibly terminate a ttsd child that ignored the clean-shutdown EOF.
///
/// Escalates in stages: SIGTERM gives the Python process a chance to run
/// cleanup (flush logs, atexit handlers); SIGKILL only if it is still
/// alive after the grace period.
#[cfg(unix)]
async fn force_kill(child: &mut Child) {
    if let Some(pid) = child.id() {
        // SAFETY: plain signal send. The pid is still ours: the caller's
        // timed-out wait() is cancel-safe and only dropped the future, so
        // the child has not been reaped — it is alive or a zombie, and a
        // zombie holds its pid, so the OS cannot have recycled it.
        let _ = unsafe { libc::kill(pid as i32, libc::SIGTERM) };
    }
    match timeout(Duration::from_secs(2), child.wait()).await {
        Ok(Ok(status)) => {
            info!(target: "ttsd", "exited after SIGTERM: {status}");
        }
        Ok(Err(e)) => {
            warn!(target: "ttsd", "wait() after SIGTERM failed: {e}");
        }
        Err(_) => {
            warn!(target: "ttsd", "still alive 2 s after SIGTERM, sending SIGKILL");
            let _ = child.start_kill();
            let _ = child.wait().await;
        }
    }
}

/// Windows has no SIGTERM (and no `libc::kill` to send it with) — go
/// straight to start_kill. ttsd is not shipped on Windows anyway; this
/// variant exists so the crate compiles there.
#[cfg(not(unix))]
async fn force_kill(child: &mut Child) {
    let _ = child.start_kill();
    let _ = child.wait().await;
}

/// Write one request to stdin and read one response line from stdout.
async fn handle_one_request(
    stdin: &mut tokio::process::ChildStdin,
    stdout_lines: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
    req: TtsRequest,
) -> Result<TtsResponse, TtsError> {
    // Serialize request to a single JSON line.
    let mut line = serde_json::to_string(&req).map_err(TtsError::Json)?;
    line.push('\n');

    stdin
        .write_all(line.as_bytes())
        .await
        .map_err(TtsError::Ipc)?;
    stdin.flush().await.map_err(TtsError::Ipc)?;

    // Read the response line. None means the subprocess closed stdout (i.e. died).
    let response_line = stdout_lines
        .next_line()
        .await
        .map_err(TtsError::Ipc)?
        .ok_or(TtsError::Died)?;

    serde_json::from_str::<TtsResponse>(&response_line).map_err(TtsError::Json)
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // --- map_via_spans ---

    fn span(
        norm_start: usize,
        norm_end: usize,
        orig_start: usize,
        orig_end: usize,
    ) -> CharMappingEntry {
        CharMappingEntry {
            norm_start,
            norm_end,
            orig_start,
            orig_end,
        }
    }

    #[test]
    fn map_via_spans_merges_multiple_overlapping_spans() {
        // Three spans intersect [2, 10). The result must be the smallest
        // original interval that contains them all: min(orig_start) over the
        // intersecting spans, max(orig_end). The middle span lowers best_start
        // (2 < 5) but leaves best_end untouched (6 < 8); the last span raises
        // best_end (14 > 8) but leaves best_start untouched (10 > 2) — so every
        // arm of both `match` blocks is exercised.
        let spans = vec![span(0, 4, 5, 8), span(4, 8, 2, 6), span(8, 12, 10, 14)];
        assert_eq!(map_via_spans(&spans, 2, 10), (2, 14));
    }

    #[test]
    fn map_via_spans_breaks_on_span_starting_at_or_after_norm_end() {
        // Once a span begins at/after norm_end the scan stops: later spans are
        // assumed sorted and cannot intersect. The trailing span here *would*
        // intersect [0, 5) if reached, so a result of (0, 3) — not (0, 200) —
        // proves the early `break` fired.
        let spans = vec![
            span(0, 3, 0, 3),
            span(5, 10, 50, 60),  // norm_start (5) >= norm_end (5) → break
            span(1, 2, 100, 200), // unreachable due to the break above
        ];
        assert_eq!(map_via_spans(&spans, 0, 5), (0, 3));
    }

    #[test]
    fn map_via_spans_falls_back_to_norm_offsets_when_no_span_intersects() {
        // Every span ends at/before norm_start, so all are skipped and neither
        // best_start nor best_end is set. The fallback returns the normalized
        // offsets unchanged.
        let spans = vec![span(0, 5, 0, 3), span(5, 8, 3, 6)];
        assert_eq!(map_via_spans(&spans, 10, 15), (10, 15));
    }

    // --- TtsRequest serialization ---

    #[test]
    fn warmup_serializes_correctly() {
        let json = serde_json::to_string(&TtsRequest::Warmup).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["cmd"], "warmup");
        // Warmup has no extra fields.
        assert_eq!(v.as_object().unwrap().len(), 1);
    }

    #[test]
    fn shutdown_serializes_correctly() {
        let json = serde_json::to_string(&TtsRequest::Shutdown).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["cmd"], "shutdown");
        assert_eq!(v.as_object().unwrap().len(), 1);
    }

    #[test]
    fn synthesize_serializes_all_required_fields() {
        let req = TtsRequest::Synthesize {
            text: Arc::from("привет мир"),
            speaker: Arc::from("xenia"),
            sample_rate: 48000,
            out_wav: Arc::from("/tmp/test.wav"),
            char_mapping: None,
            chunk_limit: None,
        };
        let json = serde_json::to_string(&req).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();

        assert_eq!(v["cmd"], "synthesize");
        assert_eq!(v["text"], "привет мир");
        assert_eq!(v["speaker"], "xenia");
        assert_eq!(v["sample_rate"], 48000);
        assert_eq!(v["out_wav"], "/tmp/test.wav");
        // char_mapping and chunk_limit are None → must be absent (skip_serializing_if)
        assert!(v.get("char_mapping").is_none());
        assert!(v.get("chunk_limit").is_none());
    }

    #[test]
    fn synthesize_with_char_mapping_includes_it() {
        let mapping: Arc<[CharMappingEntry]> = Arc::from(vec![CharMappingEntry {
            norm_start: 0,
            norm_end: 6,
            orig_start: 0,
            orig_end: 12,
        }]);
        let req = TtsRequest::Synthesize {
            text: Arc::from("привет"),
            speaker: Arc::from("xenia"),
            sample_rate: 48000,
            out_wav: Arc::from("/tmp/test.wav"),
            char_mapping: Some(mapping),
            chunk_limit: Some(900),
        };
        let json = serde_json::to_string(&req).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();

        assert_eq!(v["cmd"], "synthesize");
        assert_eq!(v["chunk_limit"], 900);
        let cm = v["char_mapping"]
            .as_array()
            .expect("char_mapping should be present");
        assert_eq!(cm.len(), 1);
        assert_eq!(cm[0]["norm_start"], 0);
        assert_eq!(cm[0]["norm_end"], 6);
        assert_eq!(cm[0]["orig_start"], 0);
        assert_eq!(cm[0]["orig_end"], 12);
    }

    // --- TtsResponse deserialization ---

    #[test]
    fn response_parses_warmup_ok() {
        let json = r#"{"ok":true,"version":"0.1.0"}"#;
        let resp: TtsResponse = serde_json::from_str(json).unwrap();
        match resp {
            TtsResponse::Ok(ok) => {
                assert!(ok.ok);
                assert_eq!(ok.extra["version"], "0.1.0");
            }
            TtsResponse::Err(_) => panic!("expected Ok variant"),
        }
    }

    #[test]
    fn response_parses_error() {
        let json =
            r#"{"ok":false,"error":"model_not_loaded","message":"Silero model is not loaded"}"#;
        let resp: TtsResponse = serde_json::from_str(json).unwrap();
        match resp {
            TtsResponse::Err(e) => {
                assert!(!e.ok);
                assert_eq!(e.error, "model_not_loaded");
                assert_eq!(e.message, "Silero model is not loaded");
            }
            TtsResponse::Ok(_) => panic!("expected Err variant"),
        }
    }

    #[test]
    fn response_parses_synthesize_ok() {
        let json = r#"{
            "ok": true,
            "timestamps": [
                {"word":"привет","start":0.0,"end":0.5,"original_pos":[0,6]},
                {"word":"мир","start":0.55,"end":0.9,"original_pos":[7,10]}
            ],
            "duration_sec": 0.9
        }"#;
        let resp: TtsResponse = serde_json::from_str(json).unwrap();
        match resp {
            TtsResponse::Ok(ok) => {
                let output: SynthesizeOutput = serde_json::from_value(ok.extra).unwrap();
                assert_eq!(output.timestamps.len(), 2);
                assert_eq!(output.timestamps[0].word, "привет");
                assert!((output.duration_sec - 0.9).abs() < f64::EPSILON);
            }
            TtsResponse::Err(_) => panic!("expected Ok variant"),
        }
    }

    // --- CharMappingEntry serialization ---

    #[test]
    fn char_mapping_entry_serializes_to_pydantic_shape() {
        let entry = CharMappingEntry {
            norm_start: 5,
            norm_end: 11,
            orig_start: 3,
            orig_end: 15,
        };
        let json = serde_json::to_string(&entry).unwrap();
        let v: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["norm_start"], 5);
        assert_eq!(v["norm_end"], 11);
        assert_eq!(v["orig_start"], 3);
        assert_eq!(v["orig_end"], 15);
    }
}
