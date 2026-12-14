## Why

Browser E2E scenarios drive the real backend through the test-only IPC bridge, but the bridge proxies commands only. Backend `bundle_download_*` events never reach the Chrome shim, so scenarios that exercise bundle installation have to emit local stand-ins and cannot verify the real progress UI. This blocks the first-run and model-dialog scenarios from observing actual backend state transitions.

## What Changes

- Tap the shared backend emitter, behind the `e2e-bridge` feature, to record the three bundle download events (`bundle_download_started`, `bundle_download_progress`, `bundle_download_finished`) in a bounded, ordered queue with monotonic sequence numbers.
- Add a loopback `POST /events` endpoint on the same gated bridge: callers pass a cursor and receive events emitted after it, each with `seq`, `name` and the unchanged event `payload`, plus a `next_cursor` for the next poll. `OPTIONS /events` gets the same CORS preflight as `/invoke`; foreign web origins remain rejected.
- Keep the default and release builds unchanged: without the feature the tap and the endpoint do not exist, and without `RUVOX_E2E_BRIDGE_PORT` no listener is started.
- Add Rust tests for the queue, the cursor contract, the HTTP framing and the no-feature build.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `e2e-harness`: the test-only bridge gains a cursor-based endpoint that forwards real backend bundle download events to the browser shim.

## Non-goals

- Changing the frontend shim, the E2E runners or any file under `e2e/` (wired separately by the harness owner).
- Forwarding Tauri events other than the three bundle download events.
- Replacing Tauri's own webview event delivery, adding SSE/long-polling, or exposing the bridge outside loopback.
- Testing a real 410 MB network download; event delivery is verified with Rust tests.

## Impact

- `src-tauri/src/e2e_bridge.rs` (queue, endpoint, HTTP routing, tests), `src-tauri/src/lib.rs` (feature-gated emitter tap, no-feature test).
- `openspec/specs/e2e-harness/spec.md` gains event delivery requirements through the archived delta.
- No new dependencies, no command handler changes, no user-visible behavior outside test builds.
