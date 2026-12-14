## Context

The test-only bridge (`src-tauri/src/e2e_bridge.rs`) already forwards named Tauri commands from a Chrome-hosted shim to the real handlers over a loopback HTTP listener. It is compiled only with `e2e-bridge` and listens only when `RUVOX_E2E_BRIDGE_PORT` is set. Bundle downloads emit progress through the shared `Emitter` (`src-tauri/src/tts/bundle_download.rs`), but those events only reach a real Tauri webview; the shim registers Tauri event listeners locally and therefore sees none of them. The first-run and model-dialog scenarios currently synthesize local events instead of observing the backend.

## Goals / Non-Goals

**Goals:**

- Give the shim the three real bundle download events, in order, with their original payloads.
- Keep the wire contract minimal and pollable with plain `fetch` from Chrome.
- Keep the bridge's existing feature/env gates and loopback-only origin policy intact for the new endpoint.

**Non-Goals:** see `proposal.md` — notably no `e2e/` edits, no other Tauri events, no SSE, no release-build impact.

## Decisions

1. **Tap the shared `Emitter` once, in `build_engine`** (`src-tauri/src/lib.rs`) rather than wrapping each download command or modifying `tts/bundle_download.rs`. All engines emit through that closure, so one feature-gated call covers every bundle path without changing production download logic. Rejected: modifying the downloader (production code gains test-only coupling) and adding per-command wrappers (three places to drift).

2. **Store events in a bounded in-process queue inside `e2e_bridge.rs`** (`OnceLock<Mutex<...>>`, 4096 entries). The bridge is a process singleton; the emitter closure is built before `app.manage(AppState)`, so a managed state would require touching `state.rs` and `test_support.rs` for no benefit. Rejected: an unbounded `Vec` (long E2E runs would leak payloads) and per-app managed state (extra wiring in every test app builder).

3. **Cursor-based `POST /events` on the same hand-written HTTP listener** instead of SSE or a new router dependency. The shim polls from an injected script; one `fetch` per tick is enough and a bounded response (256 events per call) keeps polling idempotent. Rejected: SSE (streaming state and reconnects in the shim, new dependency for a test surface) and a long-poll endpoint (interacts badly with the bridge's 30 s connection timeout and complicates the single-request-per-connection framing).

4. **Filter to the three bundle event names at the tap.** Only the documented test surface is exposed; unrelated events (`entry_updated`, `model_loading`, ...) never enter the queue.

5. **Reuse the existing CORS/Origin check and preflight handling** for `/events`. A browser shim sending `content-type: application/json` preflights the POST; the 204 response and loopback origin allowlist are shared with `/invoke`, so the new path cannot widen the bridge's exposure.

## Risks / Trade-offs

- **Queue overflow drops oldest events** → bounded at 4096 and sequence numbers stay monotonic; the shim polls frequently, and the endpoint documents that only the retained window is replayable.
- **Poll response truncation at 256 events** → `next_cursor` is the last returned `seq`, so the shim catches up on the next poll; no event is silently skipped.
- **Process-global queue shared by tests** → tests use unique payload markers and cursor baselines; production has a single bridge per process.
- **`std::sync::Mutex` in an async module** → the critical section is a short, non-awaited append/read, so no lock is held across `.await`.

## Migration Plan

No migration: the feature is off by default, no existing command or event payload changes. The browser shim is wired separately by the harness owner after this change merges.

## Open Questions

None. Exact wire contract is fixed in the spec delta and reported to the harness owner.
