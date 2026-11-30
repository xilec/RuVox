## 1. Transport

- [x] 1.1 Add `src-tauri/src/tts/progress.rs`: `SynthesisStage`, `EtaEstimator`,
      `Throttle`, `ProgressSink` and the `synthesis_progress` payload, with unit
      tests for the estimator, the throttle, the dedupe and the payload shape.
- [x] 1.2 Add `progress: ProgressSink` to `TtsEngine::synthesize_spans`; forward
      it in `EngineSwitcher`, ignore it in the default implementation.
- [x] 1.3 Create one sink per run in `spawn_synthesis` and pass it to both
      `synthesize_audio` and `finalize_audio_files`.

## 2. Producers

- [x] 2.1 Add `chunk_index` / `chunk_total` to `teratts::AudioPart` and assert
      them in the bundle-gated stream parity test.
- [x] 2.2 Report every finished chunk from the TeraTTS adapter.
- [x] 2.3 Add `encode_wav_to_opus_with_progress` and
      `encode_wav_to_opus_atomic_with_progress` (opening report, per-block
      reports, final report) with a unit test; keep the existing functions as
      no-op wrappers.
- [x] 2.4 Report the encode's frames as the `saving` stage from
      `finalize_audio_files`, and add a command-level test asserting the stage
      switch, the missing first estimate and the completing report.

## 3. Frontend

- [x] 3.1 Add `SynthesisProgressPayload` and `events.synthesisProgress` to
      `src/lib/tauri.ts`.
- [x] 3.2 Keep the latest payload per entry in a small zustand store, written
      by the listener, and clear it on any status update or removal.
- [x] 3.3 Render the stage name, keep the elapsed time and append
      «осталось ~N мин» when the estimate exists; add the RU and EN strings.
- [x] 3.4 Extend `QueueList.progress.test.tsx` with the saving stage, the
      rounded estimate, the one-minute floor, the null estimate and the
      stale-estimate reset.

## 4. Specs & docs

- [x] 4.1 OpenSpec change: proposal, design, delta specs (`ipc-commands`,
      `queue-lifecycle`, `ui`, `teratts-engine`) and this task list.
- [x] 4.2 Update the queue section of `docs/user-guide.md` and add the
      `[Unreleased]` changelog entry.
- [x] 4.3 Validate the change and archive it, syncing the delta specs into
      `openspec/specs/`.

## 5. Validation

- [x] 5.1 `cargo fmt --all -- --check`
- [x] 5.2 `RUSTFLAGS='-C link-arg=-lsonic' cargo clippy --manifest-path
      src-tauri/Cargo.toml --all-targets -- -D warnings`
- [x] 5.3 `cargo test` for the touched crates (`src-tauri`, `teratts`)
- [x] 5.4 `pnpm typecheck` and `pnpm test:unit`
