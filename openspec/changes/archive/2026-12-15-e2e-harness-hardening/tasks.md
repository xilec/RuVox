## 1. Bridge and preview contract

- [x] 1.1 Make `bool_arg` return `Result<bool, CommandError>`; accept missing/null as false and reject non-booleans with `bridge.invalid_argument`; update the `force`, `playWhenReady` and clipboard call sites.
- [x] 1.2 Accept the `display_mode` alias for `set_entry_display_mode` with a typed missing-argument error.
- [x] 1.3 Extract the production supervisor emitter into `event_emitter` and add a bridge test that records through it.
- [x] 1.4 Fix the preview override so `preview_root()`/`preview_dir` is the real directory and consumers do not append a second `preview`; cover the real storage consumer in `data_dir_override`.
- [x] 1.5 Add Rust tests for wrong-typed booleans, the `display_mode` alias and the production emitter.

## 2. Local runner and scenarios

- [x] 2.1 Add shared `config.mjs`, `wait.mjs` and `services.mjs` helpers (ports, waits, Xvfb/Vite/Chrome/app lifecycle, build-once binary).
- [x] 2.2 Convert `smoke`, `settings-engine`, `models-dialog`, `preview-scroll`, `use-cases` and `first-run` to self-starting scenarios with per-scenario ports/displays and isolated data.
- [x] 2.3 Add `run-all.mjs` with scenario/group filters, artifact cleanup, one app build and summary exit status.
- [x] 2.4 Require scenario titles/descriptions and step descriptions in manifests; update CDP timeout/close handling and event replay cursor/id semantics in the shim.
- [x] 2.5 Add a local `just e2e` recipe and package scripts; document the pre-release run and limits; remove the placeholder CI gallery/upload steps and add `--all-features` to clippy.
- [x] 2.6 Update `e2e/README.md`, `e2e/COVERAGE.md`, `docs/contributing.md` and `justfile`.

## 2a. Live-run findings

- [x] 2.7 Isolate Chrome with a scratch `HOME`/`XDG_*` tree and a short `TMPDIR`, and verify the startup path stays below the Linux socket-path limit.
- [x] 2.8 Dismiss the first-run bundle prompt in scrolling scenarios through a shared helper; wait for Settings `data-settings-loaded` before reading or toggling its fields.
- [x] 2.9 Align the use-case preview assertions with the default TeraTTS native-Latin profile while still checking that UI and backend normalize identically.

## 3. Gallery integrity

- [x] 3.1 Validate manifest captions, plain screenshot names, file existence and sha256 before rendering.
- [x] 3.2 Generate both `index.html` and `llm.md` from the validated scenarios.
- [x] 3.3 Cover gallery rendering and tampered-screenshot failure in Node unit tests.

## 4. Validation

- [x] 4.1 `cargo fmt --all -- --check`
- [x] 4.2 `cargo test --manifest-path src-tauri/Cargo.toml --features e2e-bridge`
- [x] 4.3 `cargo clippy --workspace --all-targets --all-features --no-deps -- -D warnings`
- [x] 4.4 `node --test "e2e/runner/*.test.mjs"`
- [x] 4.5 `just e2e` live run with all scenarios; inspect `manifest.json`, `index.html` and `llm.md` from the produced artifact root.
- [x] 4.6 `pnpm typecheck` and `pnpm lint` (or `pnpm test:e2e:unit` in CI shape); confirm no new failures.
- [x] 4.7 Archive the OpenSpec change and sync the `e2e-harness` spec after the live run passes.
