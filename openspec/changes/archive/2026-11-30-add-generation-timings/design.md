## Context

`spawn_synthesis` already owns the clock behind `synthesis_progress` (#402): the
run reports chunks while the engine works and frames while the command encodes.
The stage split is therefore measured, not guessed — the question is only where
to keep it and how the dialog should read it.

Constraints worth stating up front:

- `generation` snapshots live in `history.json` and are read by every later
  build, so a new field must be additive and optional.
- TeraTTS encodes while it synthesizes (#403): its save pass does not exist, so
  a `saving_ms` of `0` there would be a lie, not a measurement.
- The dialog is read-only and must render a dash for unknown values instead of
  inventing one.

## Decisions

### Measure in the command, not in the engines

The engine call and the save pass are both awaited by `spawn_synthesis`, so two
`Instant`s around them cover every engine without touching a single engine
adapter. The alternative — each engine reporting its own cost — would add an
interface field that only some engines can fill, for no better accuracy.

### `saving_ms` is optional, and its absence has a meaning

The field is written only when `AudioOutcome::NeedsEncode` came back, i.e. when
a command-side WAV → Opus encode actually ran. For TeraTTS the encode is inside
`synthesis_ms`; for a WAV fallback no encode ran at all. A `null` therefore
means "no separate save pass", which is exactly what the dialog needs to decide
whether to render the row.

### `total_ms` is the sum of the two stages

The dialog's rows must add up: a listener comparing «Синтез речи» + «Сохранение
записи» against «Всего» should never see a stray millisecond. Summing the two
measured values (rather than a third clock covering the same window) also keeps
the persisted numbers self-consistent if they are ever compared offline.

### The log line is part of the feature, not a debugging leftover

The reason this change exists is that the previous run could not be explained
after the fact. One info line per finished generation — same three numbers as
the snapshot — is cheap and makes `RUST_LOG`-level diagnosis possible without
opening the JSON. It follows the token style of the existing `synthesis
complete` line so log greps stay simple, and carries `applied` because two
back-to-back regenerations can discard a measurement that was still correctly
taken — the log has to say which of the two it describes.

### Formatting lives in the shared formatter

`formatDuration` is used by the queue card and the dialog; teaching it hours
fixes the `120:35` reading once for both. Sub-minute stage costs need a decimal,
which is a different shape: `formatSeconds` renders the number with the active
locale's separator and the i18n template supplies the unit, keeping «1,5 с» and
"1.5 s" correct in both languages.

## Risks

- **Long-running runs**: an aborted or failed run records nothing — the snapshot
  is only written on success, so a cancelled regeneration keeps the previous
  numbers. Accepted: the numbers describe the audio the entry actually holds.
- **Clock skew**: the durations come from monotonic `Instant`s, so a system clock
  step cannot produce a negative or wild value.
- **Snapshot growth**: three integers per entry, only on the newest snapshot;
  `history.json` stays well under the size that matters.
