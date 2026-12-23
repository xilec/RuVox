## Why

Пasting with `Ctrl+V` (`Cmd+V`) is the fastest way to narrate text, but it is
the one clipboard path with no validation at all: `AppShell` runs it with the
preview gate hard-coded off (`previewEnabled: false`), so a text the active
engine cannot read (a stray `|`, a markup fragment, an unsupported symbol)
goes straight into the queue and is synthesized anyway. The Add button does
the same paste through `PreviewDialog`, where the engine's readability probe
reports the character — so the same clipboard content warns when added by
click and stays silent when added by hotkey.

## What Changes

- `Ctrl+V` (`Cmd+V`) keeps ingesting directly, but first runs the same
  readability probe the preview dialog uses (`commands.previewNormalize` on the
  text that would be synthesized). A reported unreadable character blocks the
  ingestion and opens a modal carrying the dialog's own unreadable-character
  card — the character, its code point, its position, the source snippet and
  the «Скопировать промпт ошибки» / «Сообщить об ошибке» actions; a
  normalization failure surfaces its own error notification.
  Nothing is added to the queue and no synthesis starts.
- `Ctrl+Shift+V` (`Cmd+Shift+V`) becomes the "validated paste with the dialog":
  it runs the Add flow with the `preview_dialog_enabled` gate — dialog open
  when the gate is on (the unreadable-character card then shows inside it, as
  today), direct ingestion when the gate is off.
- `Ctrl+V` on a plain flavor whose HTML twin yields no readable text keeps its
  silence (a passive paste must not nag with «Буфер обмена пуст»).
- The tray «Добавить» item and the Add-button direct paths stay as they are.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `preview-dialog`: the "Add flow gating" requirement gains the paste entry
  points — the dialogless `Ctrl+V` validation, the dialog-gated `Ctrl+Shift+V`,
  and the empty-paste silence that stays specific to the passive path.
- `html-ingestion`: the "HTML clipboard detection" requirement stops describing
  paste as an ungated path — paste now either validates before ingesting
  (`Ctrl+V`) or respects the gate (`Ctrl+Shift+V`).

## Impact

- `src/components/AppShell.tsx` — paste handler split into the validating
  direct path and the gated `Ctrl+Shift+V` path; a shared probe helper.
- `src/dialogs/UnreadableReportCard.tsx` (+ `.module.css`) — new: the
  unreadable-character card and its two report actions, extracted from
  `PreviewDialog` so the paste modal and the dialog share one implementation.
- `src/dialogs/PasteErrorDialog.tsx` — new: the modal that shows the card for
  a refused paste.
- `src/components/AppShell.paste.test.tsx` — new: paste validation, blocking
  and the gated variant.
- `src/i18n/ru.ts`, `src/i18n/en.ts` — reused as-is: the card's strings.
- `docs/user-guide.md` — the hotkey table and the "Добавление текста" section.
- `CHANGELOG.md` — an `[Unreleased]` entry.
- No backend, IPC, storage, TTS or normalization changes: the probe reuses the
  existing `preview_normalize` command.

## Non-goals

- Not adding a global (OS-level) hotkey: paste stays window-scoped, like every
  other RuVox shortcut.
- Not changing what the preview dialog validates or how it reports (its card,
  its report actions and its «Синтезировать» gating stay as they are).
- Not validating the tray «Добавить» item or the Add-button direct path — they
  keep their current behavior.
- Not blocking ingestion on a `Readable`/`Unknown` probe answer: a busy or
  unloaded engine must never refuse a paste.