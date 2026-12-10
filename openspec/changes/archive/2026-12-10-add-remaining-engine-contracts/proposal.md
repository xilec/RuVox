# Give the remaining in-process engines the shared streaming contract

## Why

Epic #415 made `tts_engine::StreamingEngine` the runtime contract of every
in-process engine. TeraTTSv2 and GigaEdge implement it, and the DSH sidecar
already drives one host path through it. Two in-process engines are still
outside the contract — `silero-native` (a crate) and Piper (an application
module) — while the `tts-engine` specification says every in-process engine
SHALL implement it.

Without them the contract is not a migration target: the application keeps
engine-specific synthesis paths for half of its engines, and the drift the
contract exists to remove stays in `src-tauri`.

The `ttsd` sidecar is a Python subprocess, not an in-process engine, so it is
out of scope here.

## What Changes

- `silero-native` implements `StreamingEngine`: 24 000 Hz by default (the
  application's default), `load_with_rate` for 8/24/48 kHz, the bundle
  speakers as voices, `silero_native::profile::PROFILE`, a zero paragraph
  pause, chunk-by-chunk emission through the sink, voice-then-text validation
  before the first sample, and `CancelToken` polling between chunks. The crate
  adopts the shared `tts_engine::Error` (dropping its local `EngineError`) and
  teaches `manifest.json` a `format_version` (absent means version 1, so
  existing bundles keep loading), so `load` reports missing, corrupt and
  incompatible bundles as the shared variants.
  `silero-native/tests/conformance.rs` runs the twelve rules against
  `SILERO_NATIVE_BUNDLE`.
- A new workspace crate `piper-engine` takes the Piper model code out of
  `src-tauri`: the voice catalogue, the text profile and chunk bound, the
  chunked synthesis driver, the voice loader (ORT session with the memory
  pattern cache disabled), wordless-text rules, and a new `manifest.json`
  bundle format for a downloaded voice. `piper_engine::Engine` implements
  `StreamingEngine` with the voice picked by `load`, the catalogue profile, the
  450 ms paragraph pause, chunk-by-chunk sink emission and cancellation
  between chunks. `piper-engine/tests/conformance.rs` runs the twelve rules
  against `PIPER_BUNDLE`.
- Piper voice bundles gain `manifest.json` (format version 1, per-file size and
  sha256): the downloader writes it after installing a voice, and the
  application backfills it once for voices installed before this change. The
  contract `load` verifies it and never repairs; the one-time write is the
  application's migration, not the engine's.
- The application's Piper adapter stays the `TtsEngine` implementation (WAV
  writing, timestamps, progress, warmup) but uses the crate for loading,
  planning and chunk-driven synthesis; `src-tauri` loses its `piper-rs`/`ort`
  Piper glue.

## Non-goals

- No change to the acoustic models, bundles or synthesized audio.
- No migration of the application adapters onto the contract (that is #420's
  `TimedEngine` work, and a follow-up for the engines this change adds).
- No `ttsd` contract: the subprocess protocol returns one WAV per request, so
  progressive emission needs a protocol change on both sides; the sidecar
  stays behind the application-level `TtsEngine` trait.
- No change to text normalization, the pipeline or the frontend.

## Impact

- Affected specs: `silero-native-engine`, `piper-engine` — both gain the shared
  streaming contract, and `piper-engine` gains the voice-bundle format.
- Affected code: `silero-native` (error adoption, bundle format, contract,
  tests), the new `piper-engine` crate (moved code, manifest, contract), the
  application's Piper adapter and downloader, workspace `Cargo.toml`,
  `justfile`, `AGENTS.md`, `docs/development.md`.
- No user-visible behavior change; a Piper voice installed before this change
  is hashed once at first load and gets a `manifest.json`.
