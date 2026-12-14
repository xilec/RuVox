## Context

The existing browser harness injects a fake `window.__TAURI_INTERNALS__`, which is useful for frontend-only checks but cannot validate backend behavior. Tauri's webview has no CDP, so the browser driving the UI must be Chrome; the backend therefore has to be reachable over plain HTTP. Model channels already accept `RUVOX_MODEL_CHANNEL_BASE`, so a local fixture server can replace GitHub without changing download code.

## Goals / Non-Goals

**Goals:**

- Exercise real command handlers from a CDP-driven browser.
- Keep the bridge absent from release builds and disabled by default in development.
- Isolate data directories and ports per run.
- Produce screenshots and a manifest for later visual review.

**Non-Goals:**

- New user-facing features or changes to the Tauri command wire format.
- Replacing Rust command-level tests.
- Strict image comparison.

## Decisions

- **Cargo feature plus env flag.** The bridge module is compiled only with `e2e-bridge`; the listener starts only when `RUVOX_E2E_BRIDGE_PORT` is set. Alternative: env-only runtime flag — rejected because release binaries would still ship the code.
- **HTTP `/invoke` endpoint.** Body `{cmd, args}`; response is the command result or the typed `CommandError` JSON. Alternative: WebSocket — rejected as unnecessary for request/response scenarios; progress events can be asserted through UI state.
- **Explicit command match.** A gated match dispatches the command subset needed by scenarios, using existing handlers and helpers. Alternative: generic reflective dispatch — rejected because Tauri's `generate_handler!` is not introspectable at runtime.
- **`RUVOX_DATA_DIR` override at the existing data-root source.** Alternative: moving files after startup — rejected because it would touch real user data.
- **Node-based runner with global WebSocket.** No new npm dependency; CDP commands used by scenarios are few.

## Risks / Trade-offs

- [Feature-gated code rots between runs] → CI builds and tests with `--features e2e-bridge` on every change to `src-tauri`.
- [Bridge exposes real file operations on localhost] → loopback only, opt-in flag, never in release builds; documented as test-only.
- [Fixture bundle differs from production manifest] → assertions cover command behavior and file presence, not model quality.

## Migration Plan

No data migration. Ship the feature behind the gate; enable it only in the E2E CI job.

## Open Questions

None.
