## 1. Build graph and crate isolation

- [ ] 1.1 Remove `piper-engine` from the workspace `members` and from the `src-tauri` path dependency; regenerate `Cargo.lock`.
- [ ] 1.2 Verify `cargo metadata` has no `piper-engine` node reachable from `src-tauri`; leave `piper-engine/` in the repository with a README note that it is unbuilt standalone source.
- [ ] 1.3 Remove the Piper adapter and path dependency from the benchmark crate; keep the crate itself buildable for the remaining engines.

## 2. Rust backend: engines, IPC and storage

- [ ] 2.1 Keep `EngineKind::Piper` only for deserializing stored entries and display helpers; remove it from availability probes, selection, synthesis dispatch and switcher paths.
- [ ] 2.2 Replace the fallback order with `teratts → gigaedge → silero_native` and append `silero` only in debug/dev builds; cover both release and debug orders with unit tests.
- [ ] 2.3 Coerce a persisted `engine: "piper"` on config load without rewriting history files; emit the existing one-shot coercion alert.
- [ ] 2.4 Remove Piper voice download IPC commands, events and auto-download-on-synthesis behavior; update IPC command tests.
- [ ] 2.5 Remove the Piper dictionary scope from command handling while preserving unknown scopes already stored in dictionary files.
- [ ] 2.6 Remove Piper-specific audio/timestamp/comment paths, keeping legacy `.opus` entries with `engine: "piper"` readable and playable.

## 3. Frontend: settings, model dialog and dictionary

- [ ] 3.1 Remove Piper from the engine selector, engine-kind types, voice helpers and default-config handling; update Settings/engine-selection tests.
- [ ] 3.2 Remove the Piper row from the model download dialog and the Piper voice catalog; update model-dialog tests and i18n catalogs in both languages.
- [ ] 3.3 Remove the Piper dictionary scope from the editor and pronunciation preview, keeping legacy display names for old entries.
- [ ] 3.4 Replace the first-run prompt's «Остаться на Piper» action with navigation to Settings → «Модели и голоса»; wire `AppShell`/`BundlePrompt` to open the model dialog and add a test for the decline path.
- [ ] 3.5 Keep legacy display helpers mapping the `piper` id for historical entries; add a test that the selector omits it.

## 4. Benchmark and generated metrics

- [ ] 4.1 Remove Piper from the benchmark corpus, engine adapters and committed WAV/voice results; refresh `benchmarks/engines/results/latest.json`.
- [ ] 4.2 Regenerate `src/lib/engineMetrics.generated.json` with only the remaining engines and update summary/generator tests.
- [ ] 4.3 Update the model-dialog metrics tests that still expect four engine rows.

## 5. Tooling, packaging and documentation

- [ ] 5.1 Remove Piper/espeak dependencies and `PIPER_ESPEAKNG_DATA_DIRECTORY` from `flake.nix`, `nix/devshell.nix`, CI workflows, `justfile` and deny configuration.
- [ ] 5.2 Update `docs/user-guide.md`, `README.md`/`README.en.md` and developer docs that describe Piper as an available engine or offline fallback.
- [ ] 5.3 Update OpenSpec context/config wording that still lists Piper as a shipped engine, then validate the change.

## 6. Specs and archive

- [ ] 6.1 Review all 15 delta specs against the implemented behavior; adjust any REMOVED/ADDED requirement that no longer matches the code.
- [ ] 6.2 Run `openspec validate remove-piper-engine`, archive the change, and commit the synced `openspec/specs/` tree together with the implementation.

## 7. Validation and manual pass

- [ ] 7.1 Run `cargo fmt --check`, `cargo test` for the workspace, `just lint`, `pnpm typecheck`, `pnpm lint` and `pnpm test:unit`.
- [ ] 7.2 Manual pass on a clean data directory: fresh install shows only remaining engines, first-run prompt offers a bundle, no Piper download path is reachable.
- [ ] 7.3 Manual pass with a legacy config (`engine: "piper"`) and an old Piper history entry: coercion alert appears once, old audio plays, no new synthesis uses Piper.
- [ ] 7.4 Run the repository reviewer over the branch diff; fold accepted findings into further commits and re-run the gates.
