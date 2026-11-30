## Why

A finished recording tells the listener almost nothing about how it was made.
«Параметры записи» lists the engine, the voice and the model, but not what the
wait actually cost: whether synthesis or the save pass dominated, whether a
regeneration was faster than the previous one, or whether an engine change
earned its time. The app log does not answer it either — a real two-hour
regeneration on 2026-11-30 left only ORT arena chatter and a bare
`synthesis complete` line, so the split had to be reconstructed from file
timestamps and the card's clock.

The command already measures both halves: it holds the stage clock that feeds
the `synthesis_progress` estimate (#402). Persisting those numbers with the
generation costs nothing, and the same dialog is the natural place to read them.

Along the way the duration row showed `120:35` for a two-hour recording while
the player showed `2:00:35`: the shared formatter never rolled over into hours.

## What Changes

- The generation snapshot gains `timings: { synthesis_ms, saving_ms, total_ms }`.
  `synthesis_ms` is the engine call, `saving_ms` exists only when a separate save
  pass ran (the command-side WAV → Opus encode), `total_ms` is their sum.
  Snapshots written by older builds keep parsing: the field is absent, not zero.
- Every finished generation logs one info line with the same numbers
  (`generation timings: entry_id=… synthesis_ms=… saving_ms=… total_ms=…`), so a
  slow run can be diagnosed from the log after the fact.
- «Параметры записи» shows «Синтез речи» and — when the engine encoded after
  synthesizing — «Сохранение записи» and «Всего», rendered as `1:23` above a
  minute and `1,5 с` below it in the active locale.
- `formatDuration` rolls minutes over into hours, so the queue card and the
  dialog read `2:00:35` for a two-hour recording.

## Non-goals

- Live progress inside the parameters dialog: the queue card already owns the
  stage line, the elapsed clock and the estimate.
- Per-chunk or per-lane timings; the snapshot records two stages and their sum.
- Backfilling timings for recordings made before this change — the numbers are
  measurements, so an unmeasured recording stays empty rather than guessed.
