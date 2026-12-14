# E2E harness

This directory holds the foundation for browser-driven E2E tests of RuVox (issue #454).

- `fixtures/channel-server.mjs` — serves a local model channel and a tiny verified TeraTTS bundle, so tests never download the real 410 MB bundle. Run it to get a base URL and pass it to the app as `RUVOX_MODEL_CHANNEL_BASE=<base>/channels`.
- `runner/cdp.mjs` — minimal Chrome DevTools Protocol client (Node 24 global `WebSocket`, no npm dependency).
- `runner/harness.mjs` — opens a page, injects the bridge shim, waits for modal transitions before capturing step screenshots, and records DOM layout metrics plus `manifest.json` (commit, browser version, OS, steps).
- `runner/smoke.mjs` — minimal scenario that proves `get_config` crosses the bridge into the real backend.
- `runner/first-run.mjs` — starts its own channel, Vite, Xvfb, Chrome and app; verifies the first-run bundle prompt, real download progress and the installed files.
- `runner/gallery.mjs` — builds a browsable HTML gallery from scenario manifests and screenshots.
- `runner/preview-scroll.mjs` — scenario for the normalization preview: opens a long text, enables synchronized scrolling, sends wheel events through CDP (including two in one frame), checks the other pane by relative position, and exercises a late echo; records before/after screenshots and `manifest.json`.
- `runner/models-dialog.mjs` — opens «Модели и голоса» from Settings, checks the rows against the local channel, installs the TeraTTS fixture bundle and verifies the files and UI refresh.
- `runner/models-dialog.test.mjs` — `node --test` checks for the fixture-derived expectations.
- `runner/settings-engine.mjs` — S3 scenario: Settings → «Движок и голос» with unavailable engines; checks disabled options, absence of inline downloads, the models entry point, the one-line accent status and layout overlaps.
- `runner/use-cases.mjs` — six scenario groups sharing one app/browser session: clipboard add + paste, preview format/edit/synthesize, dictionary quick-add, queue search/metadata/context menu, playback controls and hotkeys, URL import, settings search/save/reset. See [COVERAGE.md](COVERAGE.md) for the user-guide coverage table.

## Endpoints

`E2E_CDP_URL`, `E2E_APP_URL` and `E2E_BRIDGE_URL` are required for every scenario. There is no fallback to `1420`/`9222`/`17890`: those are development-server defaults, and silently using them would drive another task's app, browser or bridge. Set all three to the task-specific endpoints of the services you prepared.

- `E2E_CDP_URL` — Chrome remote debugging endpoint.
- `E2E_APP_URL` — frontend under test (Vite dev server or static server).
- `E2E_BRIDGE_URL` — Tauri test bridge (`RUVOX_E2E_BRIDGE_PORT` on the app).
- `E2E_ARTIFACTS` — artifact root, default `artifacts/e2e/local`.
- `E2E_COMMIT` — commit label written into `manifest.json`.
- `E2E_CHANNEL_BASE` — base URL of `fixtures/channel-server.mjs`; passed to the app as `RUVOX_MODEL_CHANNEL_BASE=<base>/channels`.
- `E2E_DATA_DIR` — the isolated `RUVOX_DATA_DIR` the app was started with; the scenario checks installed files under `<dir>/voices/teratts`.

## Ports per scenario

Ports are allocated per task so concurrent runs never share a service. Scenarios that launch services themselves use their own ports; for the harness-only scenarios, start the services on the listed ports and pass their URLs explicitly. No port is hardcoded in the harness.

| Scenario | Frontend | Chrome CDP | Bridge | Channel fixture |
| --- | --- | --- | --- | --- |
| `smoke.mjs` (`smoke-bridge`) | 1430 | 9224 | 17892 | — |
| `first-run.mjs` (starts its own services; `E2E_*_PORT` overrides) | 1431 | 9223 | 17891 | 14321 |
| `preview-scroll.mjs` | 1432 | 9226 | 17894 | — |
| `models-dialog.mjs` | 1433 | 9225 | 17893 | 17903 |
| `settings-engine.mjs` | 1434 | 9227 | 17895 | — |
| `use-cases.mjs` (starts its own services) | 1436 | 9228 | 17896 | 17906 (import page 17907) |

## Models dialog scenario

Start the channel server, run the frontend and the app with an isolated data dir and the channel override, then execute:

```bash
E2E_CDP_URL=http://127.0.0.1:9225 \
E2E_APP_URL=http://127.0.0.1:1433 \
E2E_BRIDGE_URL=http://127.0.0.1:17893 \
E2E_CHANNEL_BASE=http://127.0.0.1:17903 \
E2E_DATA_DIR=<isolated data dir> \
E2E_ARTIFACTS=artifacts/e2e/local \
node e2e/runner/models-dialog.mjs
```

The shim polls the bridge `POST /events` endpoint and dispatches real `bundle_download_started/progress/finished` callbacks, so progress and the completion notification come from the backend. Success is still asserted from `get_model_status` and the files on disk; the dialog is refreshed by a real reload.

## Smoke scenario

Launch Chrome with `--remote-debugging-port=9224`, run the frontend at `http://127.0.0.1:1430` (e.g. a Vite server started with `pnpm dev -- --port 1430 --strictPort`), start the app with the `e2e-bridge` feature and `RUVOX_E2E_BRIDGE_PORT=17892`, then run:

```bash
E2E_CDP_URL=http://127.0.0.1:9224 \
E2E_APP_URL=http://127.0.0.1:1430 \
E2E_BRIDGE_URL=http://127.0.0.1:17892 \
node e2e/runner/smoke.mjs
```

The shim keeps `plugin:event|listen` local so the UI can mount, and polls `POST /events` to deliver backend `bundle_download_*` events through those listeners.

## Unit checks

`pnpm test:e2e:unit` runs every `e2e/runner/*.test.mjs` with `node --test`. CI runs it on Node 24 (the global `WebSocket` used by live scenarios); no browser is started for these tests.

Screenshots are diagnostic artifacts for human review, not a pixel-diff gate.
