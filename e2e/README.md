# E2E harness

Browser-driven end-to-end checks of RuVox (issue #454) plus the pre-release
review gallery. Every scenario starts its own Vite, Xvfb, headless Chrome, real
app with the gated `e2e-bridge` feature, and local fixtures; assertions read
real UI state and real backend state through the bridge.

## Local pre-release run

From the Nix dev shell:

```bash
nix develop -c just e2e
# or, without just:
nix develop -c node e2e/runner/run-all.mjs
```

The runner builds the app once with `--features e2e-bridge` (incremental cargo
build), runs all scenarios sequentially, stops each scenario's processes, and
then validates the manifests and renders the galleries. A full run is a local
pre-release gate, not a CI job yet (see `.github/workflows/ci.yml`; wiring the
live run into CI is tracked separately).

Artifacts land under `artifacts/e2e/<commit-or-label>/`:

- `<scenario>/manifest.json` — scenario/step titles and descriptions, result,
  commit, browser/OS/viewport, step detail and DOM metrics, screenshot name and
  sha256;
- `<scenario>/NN-<step>.png` — one screenshot per step;
- `index.html` — human gallery;
- `llm.md` — compact Markdown index for an LLM reviewer, with relative
  screenshot paths and the same captions/detail.

`just e2e` clears the artifact root before a run so deleted scenarios/steps do
not linger in the gallery. `E2E_KEEP_ARTIFACTS=1` keeps previous files.
`e2e/runner/gallery.mjs` can be run separately; it validates every manifest
against its screenshots (exists, plain file name, sha256) and fails on stale or
tampered artifacts.

### Environment overrides

| Variable | Default | Purpose |
| --- | --- | --- |
| `E2E_RUN_LABEL` | short git commit | Label under `artifacts/e2e/` for `just e2e`. |
| `E2E_ARTIFACTS` | `artifacts/e2e/<label>` | Explicit artifact root for one scenario or the whole run; it must stay under `artifacts/e2e/` or `tmp/` and is cleared before a run. |
| `E2E_SCENARIOS` | all | Comma-separated subset for `run-all.mjs`. |
| `E2E_GROUPS` | all | Comma-separated `use-cases-*` group names. |
| `E2E_GIGAEDGE_BUNDLE` | installed GigaEdge bundle under `~/.local/share/ruvox/voices/gigaedge` | Real bundle linked into the isolated data root for `use-cases-real-synthesis`; when set, no other bundle is tried. |
| `E2E_APP_BIN` | built by the runner | Prebuilt binary with the `e2e-bridge` feature. |
| `E2E_SKIP_BUILD=1` | unset | Refuse to build; require `target/debug/ruvox-tauri`. |
| `E2E_CHROME` | `chromium` in PATH or Nix store | Chrome/Chromium binary. |
| `E2E_XVFB=external` | built-in Xvfb | Use an existing `DISPLAY` instead of starting Xvfb. |
| `E2E_*_PORT` | per scenario table | Override a service port. |
| `E2E_DISPLAY` | per scenario | Override the Xvfb display. |
| `E2E_DATA_DIR` | `tmp/e2e/<scenario>/data` | Isolated `RUVOX_DATA_DIR`; must stay under `tmp/`. |
| `E2E_KEEP_DATA=1` | unset | Do not wipe the data dir before a scenario. |
| `E2E_COMMIT` | current short commit | Commit label written to manifests. |

There is no fallback to `1420`/`9222`/`17890` (development-server defaults).
Each scenario owns task-specific ports and a dedicated X display and starts its
own Vite/Chrome/app services. `E2E_XVFB=external` reuses an existing display;
the URL variables are endpoint overrides for the harness, not a way to skip
starting a service.

## Scenarios

| Scenario | Manifest(s) | What it covers |
| --- | --- | --- |
| `smoke.mjs` | `smoke-bridge` | App shell renders; `get_config` reaches the real backend; no DOM overlaps. |
| `first-run.mjs` | `first-run` | First-run prompt layout, real download progress, success notification, bundle activation/config, files on disk. |
| `settings-engine.mjs` | `settings-engine` | Settings → «Движок и голос»: unavailable engines, no inline downloads, models entry, accent status, layout. |
| `models-dialog.mjs` | `models-dialog` | Inventory vs local channel, real install progress, files on disk, event-driven refresh, second engine install, active update/delete refusal, update to v2 and delete. |
| `preview-scroll.mjs` | `preview-scroll` | Normalization preview: relative-position scroll sync, two wheel events in one frame, late echo. |
| `use-cases.mjs` | `use-cases-*` (7 groups) | Clipboard add/paste/synthesis/error card, preview format/edit, dictionary before/quick-add/saved/after, queue search/status/title/note/context menu/generation params/Markdown toggle, speed/volume, URL preview+confirmation, settings search/initial/changed/gate/reset/saved, real GigaEdge synthesis with a local model and generation params. |

`use-cases.mjs` reuses one app and Chrome session across groups; each group
still gets its own page, manifest directory and reload boundary. Step
descriptions are mandatory: `step(state, name, description, action)` throws
without one, because the gallery derives its captions from the manifest.

## Ports and displays

| Scenario | Frontend | Chrome CDP | Bridge | Channel fixture | Import page | Xvfb |
| --- | --- | --- | --- | --- | --- | --- |
| `smoke.mjs` | 1430 | 9224 | 17892 | — | — | `:106` |
| `first-run.mjs` | 1431 | 9223 | 17891 | 14321 | — | `:101` |
| `preview-scroll.mjs` | 1432 | 9226 | 17894 | — | — | `:104` |
| `models-dialog.mjs` | 1433 | 9225 | 17893 | 17903 | — | `:103` |
| `settings-engine.mjs` | 1434 | 9227 | 17895 | — | — | `:105` |
| `use-cases.mjs` | 1436 | 9228 | 17896 | 17906 | 17907 | `:102` |

## Isolation and limits

The built-in Xvfb and headless Chrome never touch the user's display, cursor,
keyboard or clipboard. The app is started with a scratch `RUVOX_DATA_DIR`,
`WAYLAND_DISPLAY` cleared, and only the virtual `DISPLAY`; Chrome gets no host
`DISPLAY`. Xvfb runs with a minimal environment because inheriting the dev
shell's `LD_LIBRARY_PATH` aborts its EGL probe on the host NVIDIA driver.
Chrome gets a scratch `HOME`/`XDG_*` tree and a short `TMPDIR` under the system
temp, so it never touches `~/.config/chromium` or `~/.pki/nssdb` and its
singleton socket stays below the Linux path limit. A fresh data root raises the
first-run bundle prompt, whose Mantine modal locks page wheel events; scenarios
that scroll dismiss it with the shared `dismissFirstRunPrompt` helper.

The `use-cases-real-synthesis` group links a verified local GigaEdge bundle into
the scratch data root (`E2E_GIGAEDGE_BUNDLE`, default
`~/.local/share/ruvox/voices/gigaedge`) and fails with a clear message when no
such bundle is installed. The other scenarios and use-case groups run offline:
the model-dependent ones use the tiny fixture channel, while `smoke`,
`settings-engine` and `preview-scroll` point the startup channel probe at a
closed loopback port; the suite never downloads a model.

The Tauri process still shares the user's session D-Bus, audio/PipeWire and
other desktop services. Screenshots are Chromium rendering the real frontend
over CDP, not WebKitGTK captures, and mpv playback is not asserted because the
headless player does not report a playing state (see `COVERAGE.md`). Nested
Niri was evaluated and is not a drop-in solution: its headless backend is a
render-less test backend and its winit backend opens an ordinary window in the
host compositor. Real WebKitGTK/Niri screenshots would be a separate, larger
harness.

## Unit checks

`pnpm test:e2e:unit` runs every `e2e/runner/*.test.mjs` with `node --test`.
CI runs this suite on Node 24 (the global `WebSocket` used by live scenarios);
no browser is started. The Node tests cover the bridge shim (cursor/pending,
listener isolation, event `id`), CDP timeouts/close handling, gallery rendering
and validation, manifest wiring, and the channel fixture.
