## Context

The queue card has shown an indeterminate bar plus `Синтез… M:SS` since #335:
an elapsed timer counted from the moment the frontend saw the entry become
`processing`. Everything the run does after that — model chunks, the WAV write,
the Opus encode — is one label. After #403 TeraTTS encodes Opus *while* it
synthesizes, which shortens the wall clock but does not make the wait readable:
for the 2-hour article the same label covers ~20 minutes of synthesis (and, on
the non-TeraTTS engines, a separate ~50-minute encode).

Two independent producers know their progress: the TeraTTS engine plans every
chunk up front (`plan_chunks`), and `encode_wav_to_opus` knows the total frame
count from the WAV header. Neither knows the entry id, and the frontend knows
nothing about either. So the change needs a transport and a shared home for the
throttle and the estimate.

## Goals

- The card says which stage runs and how much of that stage is left, without a
  new event per chunk and without re-rendering the queue on every chunk.
- Elapsed time stays exactly where it is; the estimate is additive.
- No measurement → no number: the stage name alone until the first unit of a
  stage completes.
- The backend owns the estimate (it has the units and the clock); the frontend
  only renders it.
- Engines that cannot report progress keep working unchanged.

## Decisions

### 1. One event, one sink, backend-owned estimate

`synthesis_progress` carries `{ entry_id, stage, done, total, eta_sec }`.
`done`/`total` are unit-counts of the *current* stage — chunks for
`synthesizing`, WAV frames for `saving` — and `eta_sec` is derived by the backend
from the measured rate, so the frontend never has to know what a unit is.

A `ProgressSink` is created once per run in `spawn_synthesis` and passed to both
producers: the engine through a new `synthesize_spans(..., progress)` parameter,
the encode through `encode_wav_to_opus_atomic_with_progress`. The sink owns the
entry id, the emitter, the stage state, the estimator and the throttle; producers
only report `(stage, done, total)`.

Rejected: extending `entry_updated` with transient fields — it would make every
progress tick rewrite the persisted entry's shape in the frontend state and blur
the "a field changed" contract of that event. Rejected: a per-chunk event
throttled in the frontend — the render cost would move to the webview and the
estimate would have to duplicate the chunk arithmetic in TypeScript.

### 2. A defaulted trait parameter instead of engine-specific plumbing

`TtsEngine::synthesize_spans` gains `progress: ProgressSink`. Only TeraTTS uses
it; the default implementation (and the switcher forward) ignore it, so Piper,
Silero native and ttsd are untouched and the "no estimate" path is the default,
not an error. A separate `synthesize_spans_with_progress` method was rejected:
two entry points that must stay in sync for one optional concern is worse than
one parameter that most engines ignore.

### 3. Chunk index and plan size on `AudioPart`

The plan length exists only inside `teratts`, so `AudioPart` gains
`chunk_index: Option<usize>` (`None` for a pause part) and `chunk_total: usize`.
Both are already known where parts are emitted (`run_plan` has the index, the
plan slice has the length), so no new planning pass is needed. Deriving "chunks
done" from `text_start` was rejected: pause parts also have a position, and the
mapping is indirect.

### 4. Smoothed rate, one-second throttle, no dropped edges

`EtaEstimator` keeps the last 8 `(done, elapsed)` observations of the stage and
derives seconds-per-unit from the window, not from the start of the run: chunk
lengths vary, so a rate measured on the first chunk must not govern the rest.
Before the first observation the estimate is `None`; when `done == total` it is
`0`; otherwise it is `ceil(rate * remaining)` with a minimum of 1 s. The stage
clock starts at the stage's *first report*, so the time the engine spends
loading a model is not charged to the first unit, and a `total` of `0` (no plan
to measure against) counts as completion for the throttle.

The `ProgressSink` emits at most one event per second, but a stage change and a
completing report (`done == total`) always pass; a repeated identical report is
dropped even when forced. Stage transitions reset the estimator and the stage
clock, so the saving estimate never inherits the synthesis rate. The sink also has a
close gate: `cancel_synthesis` closes the run's sink (the blocking encode thread
outlives the aborted task) and the task's reaper closes it on every outcome, so
no event can arrive after the entry left `processing`.

### 5. The saving stage belongs to the command, not the engine

TeraTTS encodes inside the engine and returns `AudioOutcome::Encoded`; that run
never has a separate saving phase, and pretending otherwise would flash a stage
that does not exist. The command reports `saving` only for the engines that hand
back a staged WAV (`NeedsEncode`); a `WavFallback` run publishes the WAV without
an encode and has no saving phase either. The encode reports `(0, total)` as
soon as it has read the header, so the stage switches before the first block
finishes.

### 6. Rendering: stage label, elapsed time, optional estimate

A small zustand store (`src/stores/synthesisProgress.ts`) keeps the latest
payload per entry id, written by the `synthesis_progress` listener; the stage
line subscribes to its own entry, so a one-second tick re-renders that line and
nothing else. Any `entry_updated` for the entry clears its payload — a fresh
`processing` starts a new run and any other status ends the old one — as does
`entry_removed`, so a stale minute count never survives into the next run.
The line renders `«<stage> <M:SS>»`, appending `« · осталось ~N мин»` when
`eta_sec` is present, with `N = max(1, round(eta_sec / 60))`: whole minutes and
never zero. A percentage on the bar was rejected for this change (the issue asks
for stage and estimate; the bar stays indeterminate).

## Risks / Trade-offs

- The synthesis estimate exists only for TeraTTS, the only engine whose chunk
  plan is exposed. Other engines show the stage without a number — an honest
  gap, and the saving stage (their long phase) is measured.
- A one-second throttle is a deliberate granularity: the timer already ticks
  once per second, so the card updates at most a couple of times per second.
- The frontend map re-renders the queue list on a progress event (1 Hz at most).
  The per-row timer still re-renders only its own line.
- `AudioPart` is a public struct of the `teratts` crate; the two new fields are
  additive, but out-of-tree constructors would break. No out-of-tree consumers
  are known (the crate is published for this app).
