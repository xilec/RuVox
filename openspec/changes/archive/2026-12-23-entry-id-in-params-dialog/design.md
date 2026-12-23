## Context

The entry UUID (`EntryId = uuid::Uuid`) is generated at ingestion, stored in
every `history.json` entry and used as the audio/timestamps file stem. It is
already present in the frontend `TextEntry.id`, which
`GenerationParamsDialog` receives as its `entry` prop. The dialog is the only
place that enumerates an entry's identity facts, so the id belongs there as a
row.

## Decisions

- **Row placement:** after «Номер генерации» (`generation_count`), the last
  informational row. The id is a technical key, not a generation parameter,
  so it sits at the end rather than among the snapshot values.
- **Full UUID, no shortening:** unlike the model sha256 (truncated to 12
  chars), the id must be copy-pasteable verbatim — it is the reference key.
- **Copy action:** a small «Копировать» button next to the value, using
  `@tauri-apps/plugin-clipboard-manager` `writeText` (the same path as
  `viewerCopy`). Failures surface through the standard red error
  notification; success is silent (consistent with the viewer copy menu,
  which gives no success toast).
- **Localization:** two new keys — `generation.entry_id` (label) and
  `common.copy` (button). Both RU and EN catalogs.
- **Legacy entries:** the row renders regardless of snapshot presence,
  because the dialog can open for legacy entries and the id is always known.

## Risks / Trade-offs

- The dialog grows one row taller; acceptable for a debug-oriented field.
- No success notification for the copy — matches existing copy UX; if the
  write fails the user sees the error notification instead.