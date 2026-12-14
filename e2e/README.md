# E2E harness

This directory holds the foundation for browser-driven E2E tests of RuVox (issue #454).

- `fixtures/channel-server.mjs` — serves a local model channel and a tiny verified TeraTTS bundle, so tests never download the real 410 MB bundle. Run it to get a base URL and pass it to the app as `RUVOX_MODEL_CHANNEL_BASE=<base>/channels`.
- `runner/cdp.mjs` — minimal Chrome DevTools Protocol client (Node 24 global `WebSocket`, no npm dependency).
- `runner/harness.mjs` — opens a page, injects the bridge shim, captures step screenshots, DOM layout metrics and `manifest.json`.
- `runner/smoke.mjs` — minimal scenario that proves `get_config` crosses the bridge into the real backend.
- `runner/preview-scroll.mjs` — scenario for the normalization preview: opens a long text, enables synchronized scrolling, sends wheel events through CDP (including two in one frame), checks the other pane by relative position, and exercises a late echo; records before/after screenshots and `manifest.json`.

## Environment

- `E2E_CDP_URL` — Chrome remote debugging endpoint, default `http://127.0.0.1:9222`.
- `E2E_APP_URL` — frontend under test, default `http://127.0.0.1:1420` (the Vite/Tauri `devUrl`).
- `E2E_BRIDGE_URL` — Tauri test bridge, default `http://127.0.0.1:17890`.
- `E2E_ARTIFACTS` — artifact root, default `artifacts/e2e/local`.
- `E2E_COMMIT` — commit label written into `manifest.json`.

Launch Chrome with `--remote-debugging-port=9222`, run the frontend at `http://127.0.0.1:1420` (e.g. `nix develop -c pnpm tauri dev` or a static server on that port), start the app with the `e2e-bridge` feature and `RUVOX_E2E_BRIDGE_PORT=17890`, then run `node e2e/runner/smoke.mjs`. The shim registers Tauri event listeners locally so the UI can mount; backend-emitted events are not forwarded by the bridge yet.

Screenshots are diagnostic artifacts for human review, not a pixel-diff gate.
