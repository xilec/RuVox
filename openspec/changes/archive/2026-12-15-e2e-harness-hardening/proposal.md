## Why

The browser E2E suite is the local pre-release gate for UI and bridge changes, but
its pieces still trust too much: the test bridge silently coerces a wrong-typed
boolean to `false`, one command accepts only camelCase, and the gallery renders
whatever manifests and files it finds without checking integrity. A failing or
stale run can therefore look green or show outdated screenshots. The harness also
needs a single local entry point that starts and stops its own services and
cleans old artifacts.

## What Changes

- Make bridge boolean arguments strict: missing/null is `false`, a present
  non-boolean is a typed `bridge.invalid_argument` error. Accept `display_mode`
  as an alias for `displayMode`.
- Exercise the real production event emitter in a test instead of only calling
  the recorder directly.
- Extend manifests with scenario and step descriptions; have the gallery write
  both `index.html` and `llm.md`, validate every step's screenshot file name,
  existence and sha256, and fail instead of rendering broken or stale evidence.
- Add a local runner that builds the bridge-enabled app once, starts each
  scenario's Xvfb/Vite/Chrome/app services, stops them on exit, clears stale
  artifacts and supports scenario/group filtering.
- Fix the preview directory override so consumers use the real `<data>/preview`
  directory instead of appending a second `preview` segment.
- Document the local pre-release run and keep the live suite out of CI until a
  separate CI issue is approved.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `e2e-harness`: bridge argument validation becomes strict, and artifact
  generation/validation gains mandatory scenario/step descriptions plus the
  HTML/LLM galleries and screenshot-integrity checks.

## Non-goals

- Running the live E2E suite in CI; that stays a separate issue.
- Real WebKitGTK/mpv screenshots, nested Niri integration or desktop automation.
- Adding new production Tauri commands or forwarding more backend events.
- Downloading the real model bundles in tests.

## Impact

- `src-tauri/src/e2e_bridge.rs`, `src-tauri/src/lib.rs`,
  `src-tauri/src/commands/mod.rs`, `src-tauri/src/commands/tests.rs`,
  `src-tauri/src/paths.rs`, `src-tauri/tests/data_dir_override.rs`.
- `e2e/runner/*` (new `config.mjs`, `wait.mjs`, `services.mjs`, `run-all.mjs`),
  `e2e/README.md`, `e2e/COVERAGE.md`, `docs/contributing.md`, `justfile`,
  `package.json`, `.github/workflows/ci.yml`.
- No new dependencies, no production command changes, no user-visible behavior
  outside test builds and developer tooling.
