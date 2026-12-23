## Context

`AppShell` has two clipboard entry points that used to disagree:

- `addEntry()` (the Add button) probes both flavors, resolves the action with
  `resolveAddAction({ previewEnabled: config?.preview_dialog_enabled ?? false })`
  and honours the gate: dialog when enabled, direct ingestion when disabled.
- `handlePaste()` (the `paste` event behind `Ctrl+V`) resolves the same action
  with `previewEnabled: false` hard-coded, so it never opens the dialog and
  never validates.

The validation the user sees on the Add path is not a separate check: it lives
in `PreviewDialog`, whose right pane runs `commands.previewNormalize(text)` and
renders the backend's `unreadable` answer (`UnreadableCharacter`) as an error
card. The backend command is engine-agnostic and cheap (the probe is the
engine's own alphabet question on the normalized text), so the paste path can
reuse it without a new IPC surface.

## Goals / Non-Goals

**Goals:**

- `Ctrl+V` validates before ingesting and never synthesizes text the active
  engine cannot read.
- `Ctrl+Shift+V` keeps the full Add flow, gate included, so the dialog (and its
  card, report actions and «Синтезировать» gating) is one keystroke away.
- No new backend command, no new IPC shape, no change to what the dialog does.

**Non-Goals:**

- Global hotkeys, tray validation, Add-button direct-path validation.
- Changing the probe semantics (`Readable`/`Unknown` never block).

## Design

### 1. One probe helper, two call sites

Add `probeText(text): Promise<UnreadableCharacter | null>` inside `AppShell` —
a thin wrapper over `commands.previewNormalize(text)` that returns
`result.unreadable ?? null` and lets a rejection propagate. `handlePaste`'s
direct path awaits it before `doAddEntry`/`addHtmlEntry`; the preview dialog
keeps its own call (it needs `normalized` too, so it does not share the helper).

The probe runs on the text that would actually be synthesized — for the HTML
path that is the extracted text (`resolveIngest` output), for the plain path
the plain flavor itself. Probing the raw markup would ask the engine about
tags it never sees.

### 2. `Ctrl+V` — validate, then ingest or report

`handlePaste` keeps its current shape (flavor read, `preventDefault`,
`pending` guard) and inserts the probe into the `direct-plain` and
`direct-html` arms:

- probe answers `null` → ingest exactly as today;
- probe answers an `UnreadableCharacter` → open `PasteErrorDialog` carrying
  the dialog's own `UnreadableReportCard` (the same component, extracted out
  of `PreviewDialog`), `pending` released, nothing added;
- the probe rejects → the existing red error notification
  (`formatError(err)`), nothing added.

The `empty` arm stays silent: a passive paste must not nag with
«Буфер обмена пуст» (that hint belongs to the explicit Add click, #194).

### 3. `Ctrl+Shift+V` — the gated Add flow

`useHotkeys` gains `mod+shift+V` with `usePhysicalKeys` (it matches
`event.code` = `KeyV`), so one layout-independent binding covers every
keyboard — a per-layout character binding would have to name the key the V
key produces under ЙЦУКЕН. Its handler reads the clipboard through the plugin
and runs `resolveAddAction` with the real gate — the same code the Add button
runs. Extracting that body into `runAddFlow()` shared by the button and the
hotkey keeps one decision source instead of a copy.

### 4. Strings

Superseded by tasks 2.2: the implementation reuses the existing
`preview.unreadable.title` / `preview.unreadable.character` catalog keys
(RU/EN) instead of new `preview.paste.*` ones. The paste-error modal shows
the dialog's own card, so the facts — character, code point, line, column and
snippet — come from one component and cannot disagree with it.
### Chosen alternatives

- *A dedicated backend `validate_text` command* — rejected: `preview_normalize`
  already answers the question, adds no history entry and no synthesis, and a
  second command would duplicate the probe wiring for no gain.
- *Making `Ctrl+V` open the dialog like the Add button* — rejected by the
  user's decision: the fast path must stay fast, the dialog is the explicit
  `Ctrl+Shift+V`.
- *Client-side character filtering instead of the engine probe* — rejected:
  only the engine knows its alphabet, and a frontend guess would either block
  readable text or let unreadable through (the whole point of the probe).
- *Validating in `ingest_text` on the Rust side* — rejected: the tray and the
  Add-button direct paths share that function, and validating there would
  change behavior the change explicitly leaves alone.

## Testing

- New `src/components/AppShell.paste.test.tsx` (jsdom, real timers):
  - `Ctrl+V` with a readable probe result ingests and adds no dialog;
  - `Ctrl+V` with an unreadable probe result opens the paste-error modal and
    calls neither `addTextEntry` nor synthesis;
  - `Ctrl+V` whose probe rejects surfaces the error and adds nothing;
  - `Ctrl+Shift+V` with the gate on opens the preview dialog and creates no
    entry; with the gate off it ingests directly.
- Existing suites stay green: `pnpm typecheck`, `pnpm lint`, `pnpm test:unit`.
- OpenSpec validation for the change.
- Manual pass in the running app: paste the reported text by `Ctrl+V` (error,
  no entry) and by `Ctrl+Shift+V` (dialog with the card).