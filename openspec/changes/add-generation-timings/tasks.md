## 1. Snapshot

- [x] 1.1 Add `GenerationTimings { synthesis_ms, saving_ms: Option<u64>, total_ms }`
      to `src-tauri/src/storage/schema.rs` and `timings: Option<GenerationTimings>`
      to `GenerationParams`, both additive and optional on read.
- [x] 1.2 Serialize `saving_ms` only when present, so an engine without a save
      pass does not claim `0`.
- [x] 1.3 Add a schema test that a snapshot without `timings` parses with `None`
      and that the absent save measurement stays out of the JSON.

## 2. Measurement

- [x] 2.1 Time the engine call and the save pass in `spawn_synthesis` with
      monotonic `Instant`s.
- [x] 2.2 Build timings through one helper (`stage_timings`) that records
      `saving_ms` only for `AudioOutcome::NeedsEncode` and derives `total_ms` as
      the sum.
- [x] 2.3 Log one info line per finished generation with the same numbers.
- [x] 2.4 Extend the orchestration tests: a finished staged-WAV run records both
      stages and a total equal to their sum.

## 3. Frontend

- [x] 3.1 Add `GenerationTimings` to `src/lib/tauri.ts` as an optional field.
- [x] 3.2 Render «Синтез речи», «Сохранение записи» (only with a save
      measurement) and «Всего» in «Параметры записи».
- [x] 3.3 Add `formatSeconds` for sub-minute costs and teach `formatDuration`
      hours, so a two-hour duration reads `2:00:35`.
- [x] 3.4 Localize the rows and the seconds unit in Russian and English.
- [x] 3.5 Cover the dialog with tests: both stages and the total, synthesis alone,
      and the pre-measurement snapshot without rows; add `format` unit tests.

## 4. Documentation and archive

- [x] 4.1 Note the timings in the user guide's parameters-dialog paragraph.
- [x] 4.2 Add the `[Unreleased]` changelog entries (timings + the hours rollover).
- [ ] 4.3 Archive the change with the delta specs synced.
