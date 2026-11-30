## Why

A long entry (85 955 characters, ~2 hours of audio) showed «Синтез… 43:12» for
over an hour: the synthesis itself took ~20 minutes, then roughly 50 minutes of
pure-Rust Opus encoding ran under the same label. From the card a slow encode is
indistinguishable from a hang, and nothing tells the user when the recording will
be playable (#402). The elapsed time alone says how long the wait has been, never
how much of it is left.

The backend knows both answers. The TeraTTS engine plans every chunk before the
first one is synthesized, and the WAV-to-Opus encoder knows the frame count from
the WAV header and how many frames it has written. Reporting that as a stage plus
a remaining-time estimate turns an opaque wait into a readable one.

## What Changes

- A new `synthesis_progress` event carries `{ entry_id, stage, done, total,
  eta_sec }`: `stage` is `synthesizing` or `saving`, `done`/`total` count the
  units of that stage (synthesized chunks, then encoded WAV frames), and
  `eta_sec` is the backend's remaining-time estimate — `null` until the stage has
  a measurement.
- Streamed `teratts` parts expose their chunk index and the plan size, which is
  what makes a synthesis estimate possible without the consumer knowing the plan.
- The TeraTTS adapter reports each finished chunk into the run's progress sink;
  the synthesis command reports the Opus encoder's frames through the same sink.
- The sink smooths the rate over the last few measurements, emits at most about
  one event per second, and never throttles a stage change or the report that
  completes a stage.
- The queue card names the current stage («Синтез…» / «Сохранение…»), keeps the
  elapsed time, and appends «осталось ~N мин» once an estimate exists; before the
  first measurement the stage stands alone.
- `audio::encode_wav_to_opus` gains a progress-reporting variant; the existing
  function stays as a wrapper with a no-op callback.

## Non-goals

- A percentage on the progress bar: the bar stays indeterminate, the reading is
  the stage plus the minute estimate.
- Estimates for engines that do not know their chunk plan (Piper, Silero native,
  ttsd): they keep the stage name without a number.
- Persisting progress across a restart: like the elapsed time, the reading starts
  over with the run.
- Parallelizing or otherwise changing the encode itself; this change only
  observes it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ipc-commands`: a new `synthesis_progress` event carrying the stage, that
  stage's progress and the remaining-time estimate.
- `queue-lifecycle`: the processing card's stage line names the current stage and
  adds the estimate once it exists.
- `ui`: the queue card renders the stage and the estimate next to the elapsed
  time.
- `teratts-engine`: streamed parts report their position in the chunk plan.

## Impact

- `teratts/src/engine.rs`, `teratts/tests/stream.rs` — part plan position.
- `src-tauri/src/tts/progress.rs` — stage, estimate, throttle, event payload.
- `src-tauri/src/tts/engine.rs`, `src-tauri/src/tts/switcher.rs` — the
  `synthesize_spans` seam takes a progress sink.
- `src-tauri/src/tts/teratts/engine.rs` — reports finished chunks.
- `src-tauri/src/audio/mod.rs` — progress-reporting encode.
- `src-tauri/src/commands/synthesis.rs` — one sink per run, saving stage.
- `src/lib/tauri.ts`, `src/components/QueueList.tsx`, `src/i18n/{ru,en}.ts` —
  event and rendering.
- `docs/user-guide.md`, `CHANGELOG.md`.
