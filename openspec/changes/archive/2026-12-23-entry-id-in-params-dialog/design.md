## Context

The entry UUID (`EntryId = uuid::Uuid`) is generated at ingestion, stored in
every `history.json` entry and used as the audio/timestamps file stem. It is
already present in the frontend `TextEntry.id`, which
`GenerationParamsDialog` receives as its `entry` prop. The dialog is the only
place that enumerates an entry's identity facts, so the id belongs there as a
row.

## Decisions

- **Row placement:** first row, above the ingestion source. The id
  is the reference key users quote in bug reports, so it leads the dialog;
  the narrower modal (`size="sm"`) keeps the UUID and its values together.
- **Full UUID, no shortening:** unlike the model sha256 (truncated to 12
  chars), the id must be copy-pasteable verbatim — it is the reference key.
- **Copy action:** an icon action (`IconCopy` in an `ActionIcon` with a
  tooltip) next to the value, reusing the shared `copyText` helper from
  `viewerCopy` (`plugin-clipboard-manager` `writeText`). Failures surface
  through the standard red error notification; success is silent (consistent
  with the viewer copy menu, which gives no success toast).
- **Localization:** two new keys — `generation.entry_id` (label) and
  `common.copy` (tooltip and aria-label). Both RU and EN catalogs.
- **Legacy entries:** the row renders regardless of snapshot presence,
  because the dialog can open for legacy entries and the id is always known.

## Risks / Trade-offs

- The dialog grows one row taller; acceptable for a debug-oriented field.
- No success notification for the copy — matches existing copy UX; if the
  write fails the user sees the error notification instead.