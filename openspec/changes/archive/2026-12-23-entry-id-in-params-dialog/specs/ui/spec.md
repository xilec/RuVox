## MODIFIED Requirements

### Requirement: Recording parameters dialog (Piper retired)
The queue context menu item "Параметры записи…" — and a double-click on the
queue item, gated the same way — SHALL open a read-only dialog showing the
entry's UUID ("ID"), shown in full, with a copy-icon action that writes the
complete UUID to the clipboard, as the first data row; for legacy entries the
explanatory line precedes it. Copy failures SHALL surface through the standard
error notification. The id row SHALL render for legacy entries as well. The
following rows show the entry's ingestion source ("Источник": буфер обмена /
файл / ссылка) and the generation snapshot: engine, voice, sample rate, model
identity (name and checksum when available), app version, the code-block
narration mode used, the image narration mode used, normalized-text checksum,
audio codec and size, the measured stage costs when the snapshot carries them,
duration, generation timestamp, and the generation number
(`generation_count`). The item SHALL be
disabled for entries that have neither a snapshot nor a generation timestamp
(never synthesized).

The stage-cost rows SHALL read «Синтез речи» for `timings.synthesis_ms` and,
only when `timings.saving_ms` is present, «Сохранение записи» for it plus
«Всего» for `timings.total_ms`; a snapshot without timings SHALL render no cost
rows at all rather than dashes. To keep the rows adding up, «Всего» SHALL be
omitted whenever the save measurement is absent, because the total then equals
the synthesis figure. Costs of a minute or more SHALL render as `m:ss`, or
`h:mm:ss` past an hour; costs below a minute SHALL render with exactly one
decimal and the active locale's separator, followed by the localized seconds
unit («1,5 с» in Russian, "1.5 s" in English). The shape SHALL be chosen from the
rounded value the formatter prints, so a measurement that rounds up to a minute
renders as a clock (`1:00`), never as «60 с».

#### Scenario: Dialog shows the snapshot

- GIVEN a ready entry whose snapshot records engine `silero_native`, speaker `xenia`, and an Ogg Opus file
- WHEN the user opens "Параметры записи…" for the entry
- THEN the dialog shows the entry's UUID first, then the ingestion source, the localized engine name, the Silero speaker name (`Xenia`), the sample rate, the audio codec and size, and the generation number

#### Scenario: Both stages and their total

- GIVEN a ready entry whose snapshot records `synthesis_ms: 83000`, `saving_ms: 1500`, `total_ms: 84500`
- WHEN the user opens "Параметры записи…" for the entry
- THEN the dialog shows «Синтез речи» `1:23`, «Сохранение записи» `1,5 с` and «Всего» `1:24`

#### Scenario: Engine-side encoding shows synthesis only

- GIVEN a ready entry synthesized by an engine that encodes while it synthesizes, so the snapshot has no `saving_ms`
- WHEN the user opens "Параметры записи…" for the entry
- THEN the dialog shows «Синтез речи» and omits both «Сохранение записи» and «Всего»

#### Scenario: Absent values render as a dash

- GIVEN a ready entry whose snapshot has no model identity
- WHEN the parameters dialog is open
- THEN the model row renders a placeholder dash, not an invented value

#### Scenario: Snapshot without timings renders no cost rows

- GIVEN a ready entry whose snapshot was written before the measurement existed
- WHEN the parameters dialog is open
- THEN no «Синтез речи» or «Сохранение записи» row is rendered

#### Scenario: Legacy entry without a snapshot

- GIVEN a ready entry synthesized by an older build (`generation` is null, `audio_generated_at` is set)
- WHEN the user opens "Параметры записи…" for the entry
- THEN the dialog opens, shows the generation timestamp and duration where known, an explanatory line that parameters were not recorded, dashes for unknown values, and the entry id row

#### Scenario: Item disabled for never-synthesized entries

- GIVEN a pending entry with no audio
- WHEN the user opens the context menu for the entry
- THEN "Параметры записи…" is disabled

#### Scenario: Dialog shows the image narration mode
- **GIVEN** a ready entry whose snapshot records `image_mode: "describe_link"`
- **WHEN** the user opens "Параметры записи…" for the entry
- **THEN** the dialog shows the localized image narration mode «Описание и ссылка»

#### Scenario: Entry id row copies the full UUID

- **GIVEN** the parameters dialog is open for an entry
- **WHEN** the user clicks the id row's copy icon
- **THEN** the clipboard receives the entry's complete UUID and no success notification is shown

#### Scenario: Copy failure surfaces as an error notification

- **GIVEN** the parameters dialog is open for an entry
- **WHEN** the clipboard write fails
- **THEN** the standard error notification is shown and the dialog stays open