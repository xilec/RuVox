## Context

`TeraTtsEngine::run_synthesis` today calls `teratts::Engine::synthesize_segments`,
which returns the whole WAV (and word timestamps) once every chunk is done. The
command then writes the staged WAV and encodes it to Ogg-Opus in
`finalize_audio_files`. For a two-hour article the encoding (~3× faster than
real time, one thread) dominates the wait and leaves the synthesis lanes idle.

The engine already has a streaming path (`synthesize_stream`) that emits one
`AudioPart` per chunk in text order, with pauses, but it deliberately skips
timestamps ("no streaming consumer needs them"). RuVox does need them for word
highlighting, so the streaming path must gain them before the app can switch.

## Goals

- Overlap the single Opus encoder with synthesis; keep one encoder instance for
  the whole utterance (no block joins, no state resets).
- Keep the existing atomic publication, WAV fallback, cancellation and error
  semantics unchanged for the user.
- Leave the buffered engine output (samples, pauses, timestamps) bit-identical.

## Decisions

### 1. Timestamps come from the same `run_plan` closure

`run_plan(..., with_timestamps, ...)` already computes `ChunkAudio::timestamps`
when asked, and the buffered path converts them to absolute time and text
coordinates. The streaming implementation reuses exactly that conversion: it
runs `run_plan` with timestamps on when the caller passes a collector, offsets
each word by the chunk's audio start and `chunk.text_start`, and appends to the
caller's `Vec<Word>`. Samples and pauses are untouched, and a bundle-gated test
asserts the buffered and streamed timestamps are equal.

Public API: `synthesize_stream_with_timestamps(&mut words, emit)`; the existing
`synthesize_stream` stays as a thin wrapper that passes no collector.

### 2. One encoder thread, fed by a bounded channel

The adapter starts a `std::thread` holding an `OpusStreamEncoder` over the
staging `.opus.part` path. The synthesis thread's emit closure does two things
with every part (chunk audio or pause silence):

1. appends the samples to the staged WAV writer (keeps the fallback intact);
2. sends a `Vec<f32>` copy of the samples through a `sync_channel` with a small
   bound (a handful of blocks) so the encoder cannot fall unboundedly behind.

The encoder thread accumulates samples, encodes 20 ms frames as soon as they are
available, and writes Ogg packets through the existing writer. At the end the
sender is dropped, the thread finalizes the stream (terminal page with the total
granule position) and joins.

Bound size is expressed in samples, not blocks: one second of audio per message
keeps channel overhead negligible while keeping memory at a few MB.

### 3. Outcome enum instead of implicit "always WAV"

`SynthesizeOutput` gains `audio: AudioOutcome`:

```rust
enum AudioOutcome {
    NeedsEncode,        // default: staged WAV, command encodes it (all engines today)
    Encoded(PathBuf),   // engine wrote a complete `.opus.part`; rename to publish
    WavFallback,        // engine tried and failed to encode; publish the WAV as-is
}
```

`NeedsEncode` is the default, so the Piper/Silero/ttsd adapters and test stubs
compile untouched. `Encoded` carries the staging path the engine chose (for
TeraTTS: the scripted WAV path with `.opus.part` appended), so the command does
not derive engine filenames. `WavFallback` tells the command to publish the
staged WAV without a second encode attempt, which would fail the same way.

### 4. Errors and cancellation

- Encoder failure: the producer marks the channel failed, keeps synthesizing and
  writing the WAV (that work is not wasted), and at the end returns
  `WavFallback`; the command renames the WAV over `<id>.wav` like today's
  fallback.
- Synthesis failure or cancellation: the producer drops the sender with a
  poisoned flag, the encoder thread aborts without finalizing, the `.opus.part`
  is removed, and the command follows its normal error path (staged WAV cleanup,
  previous audio untouched).
- Panic in the encoder thread: observed through the join handle; treated as an
  encoder failure, never unwinds into the synthesis task.

### 5. What is deliberately not done

- **Parallel block encoders.** Quality risk at joins and CPU contention; user
  chose the single-thread variant.
- **Chained Ogg.** Independent logical streams would break the single-stream
  `decode_opus_to_wav` used by audio export and confuse exact seeking.
- **A separate saving state.** The entry still becomes `ready` only after the
  whole recording is encoded and published; no new lifecycle state.
- **Progress/ETA.** Belongs to #402; the streaming pump is the natural place to
  hang it later.

## Risks

- WAV writing on the synthesis thread adds ~0.5 MB/s of sequential I/O; measured
  as negligible against model inference, but the streaming loop is the place to
  check if synthesis slows on slow disks.
- The staged WAV and the encoder compete for disk bandwidth with the same file
  set as before; peak disk usage is unchanged (WAV removed after publish).
- Encoding errors that happen mid-stream are only discovered at the end; the
  fallback keeps the recording, which is the same guarantee as today.
