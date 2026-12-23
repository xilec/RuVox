## 1. Implementation

- [x] 1.1 Add `generation.entry_id` and `common.copy` keys to the RU and EN
  catalogs.
- [x] 1.2 Render the «ID записи» row with the full UUID and a «Копировать»
  button in `GenerationParamsDialog`, after «Номер генерации»; the button
  writes the UUID via `plugin-clipboard-manager` and surfaces failures through
  the standard error notification.
- [x] 1.3 Update `docs/user-guide.md` (parameters-dialog bullet) and add a
  `[Unreleased]` entry to `CHANGELOG.md`.

## 2. Validation

- [x] 2.1 Unit tests: the id row renders with the full UUID (including for a
  legacy entry), the copy button writes the UUID, and a clipboard failure shows
  the error notification; existing dash-count assertion adjusted.
- [x] 2.2 `pnpm test:unit`, `pnpm typecheck`, `pnpm lint` green.