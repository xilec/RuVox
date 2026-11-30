# Tasks

## 1. Streaming timestamps in `teratts`

- [ ] 1.1 Add `synthesize_stream_with_timestamps(&mut Vec<Word>, emit)` reusing
      the buffered `run_plan` conversion; keep `synthesize_stream` as a wrapper
      with no collector.
- [ ] 1.2 Bundle-gated test: buffered and streamed word lists are identical.

## 2. Streaming Opus encoder in `src-tauri/src/audio`

- [ ] 2.1 Extract `OpusStreamEncoder` (open / push samples / finish) from
      `encode_wav_to_opus`; keep the WAV function as a wrapper.
- [ ] 2.2 Test: wrapper output is byte-identical to the previous implementation
      (or decodes sample-identically); push in arbitrary block sizes equals one
      push.

## 3. Publication contract

- [ ] 3.1 `SynthesizeOutput.audio: AudioOutcome` with `NeedsEncode` default,
      `Encoded(PathBuf)`, `WavFallback`.
- [ ] 3.2 `finalize_audio_files`: publish an engine-encoded part atomically,
      publish a deliberate WAV fallback without re-encoding, keep the current
      path for `NeedsEncode`.
- [ ] 3.3 Command tests for all three outcomes (rename, fallback, existing).

## 4. TeraTTS adapter streaming pipeline

- [ ] 4.1 Stream parts into the staged WAV writer and a bounded channel to one
      encoder thread; collect timestamps; return `Encoded` or `WavFallback`.
- [ ] 4.2 Cancellation/error paths: encoder thread aborts, `.opus.part` removed,
      synthesis error path unchanged.
- [ ] 4.3 App-level test or manual check that the entry becomes `ready` with an
      `.opus` recording from the streaming path.

## 5. Gates, docs, archive

- [ ] 5.1 `cargo test` for `src-tauri`, `teratts`, `audio`; clippy `-D warnings`.
- [ ] 5.2 `CHANGELOG.md` `[Unreleased]` entry.
- [ ] 5.3 Update the user guide only if any user-visible wording changes (none
      expected).
- [ ] 5.4 Archive the change and sync the delta spec.
