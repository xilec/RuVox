## Why

TeraTTSv2 synthesis and Opus encoding run back to back, so a long entry pays for
both in series. The Africa article (~86k characters, 121 minutes of audio) spent
~20 minutes synthesizing and then ~40 minutes encoding, all under the same
«Синтез…» card, before the recording became playable. During the encode phase
the synthesis lanes are idle: the encoder is the only consumer and uses roughly
one third of a core.

The same samples can be fed to a single encoder thread while the engine keeps
synthesizing. One encoder instance consuming the stream in order means no block
joins, no encoder-state resets, and no extra CPU parallelism — the encode hides
behind the synthesis instead of following it. For the Africa entry this halves
the wall-clock time (60 → ~30 minutes) without the quality risk of a parallel,
block-split encoder.

## What Changes

- `teratts`: the streaming synthesis path gains an opt-in timestamp collector.
  The buffered path still returns timestamps as today; the streamed samples and
  word timings stay identical to the buffered output.
- `src-tauri/src/audio`: extract a streaming `OpusStreamEncoder` (open, push
  samples, finish) from `encode_wav_to_opus`; keep the WAV-to-Opus function as a
  thin wrapper over it, with byte-identical output.
- The TeraTTS engine adapter streams the synthesized parts into that encoder on
  a dedicated thread while writing the staged WAV, then reports the finished
  Opus part through `SynthesizeOutput`.
- The synthesis command publishes the engine-encoded Opus part atomically. When
  the encoder failed, the adapter reports the staged WAV as the final recording
  and the command publishes it without a second (doomed) encode attempt.
- Other engines keep the current contract: they return a staged WAV that the
  command encodes as before.

Out of scope: the remaining-time estimate (#402), recovery of interrupted
queue entries (#400), and parallel block encoding.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `teratts-engine`: the streaming synthesis path can return word timestamps,
  identical to the buffered path.

## Impact

- `teratts/src/engine.rs` — opt-in timestamp collection in the streaming path.
- `teratts/tests/stream.rs` — bundle-gated equivalence test.
- `src-tauri/src/audio/mod.rs` — streaming encoder extraction, tests.
- `src-tauri/src/tts/engine.rs` — `SynthesizeOutput.audio` outcome enum.
- `src-tauri/src/tts/teratts/engine.rs` — streaming pipeline into the encoder.
- `src-tauri/src/commands/synthesis.rs` — publish an engine-encoded part or a
  deliberate WAV fallback; all existing atomicity rules stay.
- `CHANGELOG.md` — one `[Unreleased]` line.
