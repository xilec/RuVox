## Why

Piper was added as a zero-download, in-process fallback for offline installs, but its voice files are downloaded on demand like every other engine's model. The deterministic quality run gives Piper the worst signal subscore (36/100, versus 66–73 for the other engines), and its `piper-rs`/`espeak-ng` dependency chain costs build and packaging time without a remaining advantage. Remove it from the set of selectable engines.

## What Changes

- **BREAKING** Remove Piper from engine selection, availability probing, IPC download commands, Settings and the model download dialog. The engine list becomes Silero Native, TeraTTSv2, GigaEdge and (where shipped) the `ttsd` Silero fallback.
- Replace the first-run prompt's «Остаться на Piper» action with navigation to Settings → «Модели и голоса»; declining no longer keeps the app on a removed engine.
- **BREAKING** Coerce a persisted `engine: "piper"` on load; the automatic fallback order becomes `teratts → gigaedge → silero_native`, with `silero` appended only while running the Vite dev server (`tauri dev`, `import.meta.env.DEV`) where the `ttsd` sidecar exists. A fresh install now needs one bundle download — no engine works fully offline in release builds.
- Keep existing history entries and their audio playable. The `piper` engine id may remain only as a legacy value in stored entries and their display names; it is never offered as a selectable engine.
- Keep the `piper-engine/` crate in the repository as source, but remove it from the Cargo workspace and from the `src-tauri` path dependency so it is not built by default.
- No benchmark harness exists on this branch base; record a follow-up to reconcile Piper removal when the quality-metrics branch lands.
- Remove Piper-specific text profiles, dictionary scope, word-timestamp producer, packaging environment (`PIPER_ESPEAKNG_DATA_DIRECTORY`) and UI copy.
- Update `docs/user-guide.md`, CI, Nix flakes and the OpenSpec capabilities that currently define Piper behavior.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `piper-engine`: remove the capability entirely (delta with a REMOVED requirement).
- `ipc-commands`: remove `download_piper_voice`, Piper availability/config fields and Piper-specific oversized-input scenarios.
- `model-bundles`: remove the Piper voice row, expandable voice list and update/skip behavior.
- `multi-language-synthesis`: remove the Piper text profile and its code/native-reading scenarios.
- `storage`: coerce legacy `engine: "piper"`; keep legacy entries readable; drop Piper-specific audio/format scenarios.
- `ui`: remove Piper from the engine selector and download prompt; change the coercion alert away from Piper.
- `user-dictionary`: remove the Piper dictionary scope and its pronunciation-preview behavior.
- `text-chunking`, `text-pipeline`, `text-display`, `word-highlight`: remove Piper-specific split, normalization, voice-name and timestamp scenarios.
- `linux-runtime`, `windows-runtime`, `windows-installer`: drop Piper voice resources and `PIPER_ESPEAKNG_DATA_DIRECTORY` setup.
- `teratts-engine`: drop the Piper comparison in the sample-rate requirement.

## Impact

- Rust: `src-tauri` TTS adapters, availability/supervisor/switcher, commands, storage config, audio paths, `Cargo.toml` workspace and dependency graph.
- Frontend: engine selection, settings, model dialog, dictionary modal, i18n catalogs and their tests.
- Tooling: `flake.nix`, `nix/devshell.nix`, CI workflows and `justfile`.
- Docs/specs: `docs/user-guide.md`, `README.md`/`README.en.md` where relevant, and the capability deltas listed above.

## Non-goals

- Do not delete existing Piper voice files or history audio from user data directories.
- Do not delete the `piper-engine/` source directory from the repository; it becomes an unbuilt standalone crate.
- Do not change quality/speed scoring for the remaining engines or the model dialog work carried on a separate branch.
- Do not introduce a new offline engine to replace Piper.
