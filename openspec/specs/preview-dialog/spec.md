# Preview Dialog Specification

## Purpose

Covers the normalization preview dialog (FF 1.1): a floating, non-modal window (`src/dialogs/PreviewDialog.tsx`) that shows the clipboard text and its normalized form side by side before synthesis, lets the user edit the source text with live re-normalization, and only then creates a queue entry. Also covers the `preview_normalize` backend command and the `preview_dialog_enabled` configuration gate that controls whether the dialog appears in the Add flow.
## Requirements
### Requirement: Add flow gating

The Add-button flow SHALL probe both clipboard flavors before deciding:
a best-effort `navigator.clipboard.read()` for the `text/html` flavor, and
the plain text via
`tauri-plugin-clipboard-manager::readText()` (the only clipboard path that
works reliably on Wayland/KDE Plasma 6; WebKit's `navigator.clipboard` is
permission-gated, while on WebView2/Chromium it succeeds after a one-time
permission grant). Both reads are best-effort; the plain result is *used*
only when no HTML flavor exists or — on the direct path — when HTML
extraction yields no readable text.

When `config.preview_dialog_enabled` is `true` (the default in
`storage::schema::UIConfig::default`), the system SHALL open `PreviewDialog`
for **either** flavor — HTML content SHALL NOT bypass the dialog:

- HTML flavor present → the dialog opens pre-filled with the raw HTML markup
  and the source-format selector initialized to the auto mode; the effective
  source format is the detected one (`html` for clipboard markup).
- Only plain text present → the dialog opens pre-filled with the plain text
  and the selector initialized to the auto mode; the effective source format
  is the detected one. `UIConfig.text_format` is no longer consumed by the
  dialog — and, after this change, by any frontend code at all; the field
  stays in the schema untouched.
- Neither → no dialog; a neutral blue «Буфер обмена пуст» hint is shown.

When `preview_dialog_enabled` is `false`, no dialog opens and the flow is
the direct ingestion path: HTML flavor → HTML ingestion (plain fallback when
extraction yields no readable text), otherwise plain-text ingestion. Because
no dialog asked the user, these paths SHALL record the source format the
system actually ingested by content detection (`detectFormat(text)`) as the
entry's immutable `format`; the plain-flavour fallback SHALL be classified
the same way. The same detection-based rule applies to an import that falls
back to the direct path without a dialog. A detected `html` recorded on
this path carries no stored markup (the markup was not retained): the
viewer does not trust it as proof of an HTML source, re-derives the
source, and — when detection still yields `html` — renders the original
text through the sanitized HTML path (text-display spec, "Display mode
switching").

An empty clipboard or a clipboard read failure SHALL surface the neutral
«Буфер обмена пуст» hint, not an error notification (on Windows an empty
clipboard surfaces as a read error from the plugin).

`AppShell` SHALL load `UIConfig` once per mount for this decision and treat
a config load failure as "dialog disabled".

The same gating decision SHALL apply to every import entry point (drag &
drop, «Файл…», «Файл с кодировкой…», «По ссылке…»): with the gate enabled,
the imported source opens the `PreviewDialog` pre-filled with its decoded
text or fetched markup — it SHALL NOT create an entry directly. Import
failures that happen before any text exists (undecodable file, fetch error,
SPA shell) SHALL surface their own error notifications instead of opening
the dialog.

The two paste hotkeys SHALL be the two ways in:

- `Ctrl+V` (`Cmd+V`) — the fast path. It SHALL NOT open the preview dialog
  and SHALL NOT create an entry before validating: the text that would be
  synthesized (the extracted text for an HTML flavor, the plain flavor
  otherwise) SHALL first be run through the same readability probe the dialog
  uses (`commands.previewNormalize`). A reported unreadable character SHALL
  block the ingestion and open a modal carrying the dialog's own
  unreadable-character card — the character, its code point, its 1-based line
  and column, the source snippet, and the «Скопировать промпт ошибки» /
  «Сообщить об ошибке» actions — dismissable by Escape or its close button;
  a probe failure SHALL surface its own error notification. In both cases no
  entry is created and no synthesis starts.
- `Ctrl+Shift+V` (`Cmd+Shift+V`) — the gated path. It SHALL run the Add flow
  with the `preview_dialog_enabled` gate exactly like the Add button: the
  dialog opens when the gate is on, direct ingestion when it is off.

An empty paste (`Ctrl+V` with neither flavor carrying text) SHALL stay
silent: the passive path SHALL NOT show the «Буфер обмена пуст» hint that
belongs to the explicit Add click.

#### Scenario: Dialog opens for HTML clipboard content

- GIVEN `preview_dialog_enabled` is `true` and the clipboard holds
  `text/html` copied from a browser
- WHEN the user clicks Add
- THEN the preview dialog opens pre-filled with the raw HTML markup, the
  source-format selector is set to the auto mode showing the detected `html`,
  and no queue entry is created yet

#### Scenario: Dialog opens when enabled

- GIVEN `preview_dialog_enabled` is `true` and the clipboard contains only
  plain text
- WHEN the user clicks Add
- THEN the preview dialog opens pre-filled with the clipboard text, the
  source-format selector is set to the auto mode, and no queue entry is
  created yet

#### Scenario: Direct add when disabled

- GIVEN `preview_dialog_enabled` is `false`
- WHEN the user clicks Add
- THEN no dialog opens: HTML content is ingested through the HTML path,
  plain text goes to `commands.addTextEntry(text, true)` directly, and the
  entry records the content-detected source format (`plain`, `markdown`, or
  `html`) as its immutable `format`

#### Scenario: Plain fallback records its detected format

- GIVEN `preview_dialog_enabled` is `false` and the clipboard holds HTML
  markup that yields no readable text, with a plain-text flavor present
- WHEN the user clicks Add
- THEN the plain flavor is ingested and the entry records the format detected
  from that text

#### Scenario: Empty clipboard is a hint, not an error

- GIVEN the clipboard is empty (or the read fails)
- WHEN the user clicks Add
- THEN a neutral blue «Буфер обмена пуст» notification is shown and nothing
  else happens

#### Scenario: Unreadable HTML with no plain text is the same hint

- GIVEN `preview_dialog_enabled` is `false`, the clipboard holds HTML markup
  that yields no readable text, and no plain-text flavor
- WHEN the user clicks Add
- THEN a neutral blue «Буфер обмена пуст» notification is shown and no
  entry is created

#### Scenario: Fast paste validates before ingesting

- GIVEN the clipboard holds plain text the active engine cannot read
- WHEN the user presses `Ctrl+V` in the main window
- THEN no entry is created, no synthesis starts, and a modal shows the
  unreadable-character card with the character, its code point, its position
  and the two report actions

#### Scenario: Fast paste ingests readable text without a dialog

- GIVEN the clipboard holds text the active engine reads
- WHEN the user presses `Ctrl+V` in the main window
- THEN the entry is created directly and the preview dialog never opens

#### Scenario: The paste-error modal closes on Escape

- GIVEN the paste-error modal is open for a refused paste
- WHEN the user presses Escape
- THEN the modal closes and no entry is created

#### Scenario: Shift-paste opens the dialog when the gate is on

- GIVEN `preview_dialog_enabled` is `true`
- WHEN the user presses `Ctrl+Shift+V` in the main window
- THEN the preview dialog opens with the clipboard text and no entry is
  created yet

#### Scenario: Shift-paste ingests directly when the gate is off

- GIVEN `preview_dialog_enabled` is `false`
- WHEN the user presses `Ctrl+Shift+V` in the main window
- THEN no dialog opens and the text is ingested like the Add button's direct
  path

#### Scenario: An empty paste stays silent

- GIVEN the clipboard holds no text in either flavor
- WHEN the user presses `Ctrl+V` in the main window
- THEN nothing is added and no notification is shown

#### Scenario: Dropped file respects the gate

- GIVEN `preview_dialog_enabled` is `true`
- WHEN the user drops a `.txt` file onto the window
- THEN the preview dialog opens pre-filled with the decoded text and no
  entry is created until confirmation

#### Scenario: Dropped file ingests directly when disabled

- GIVEN `preview_dialog_enabled` is `false`
- WHEN the user drops a `.txt` file onto the window
- THEN no dialog opens and an entry is created from the decoded text at once

#### Scenario: Failed import never opens the dialog

- GIVEN `preview_dialog_enabled` is `true`
- WHEN the user imports a URL that responds with HTTP 403
- THEN the localized error notification is shown, no dialog opens, and no
  entry is created

### Requirement: Floating non-modal window

The system SHALL implement the dialog as a floating, non-modal window via `react-rnd` inside a Mantine `Portal`, so it sits above the app (z-index `--ruvox-preview-z`, below Mantine notifications) without blocking the UI underneath.

The `Rnd` element SHALL be anchored inside a viewport-sized fixed container (`.viewportContainer`, `position: fixed; inset: 0; pointer-events: none`) so that its `(x, y)` coordinates are viewport coordinates regardless of document scroll. The window SHALL be draggable by its header ("Предпросмотр нормализации") and resizable from any edge or corner, with a minimum size of 560×380, an initial size of 900×620, centered on every open.

Pressing ESC SHALL close the dialog, equivalent to Cancel. The header close button SHALL behave the same way.

While the dialog is open, Enter and Space SHALL activate the focused footer control — the primary action («Синтезировать» / «Перегенерировать»), «Отмена», «Редактировать», «В словарь», the checkboxes, and the «Read Now» switch (all marked `data-preview-footer`) — and nothing else: Enter outside a footer control (for example in the edit textarea) keeps the control's native behavior and the dialog ignores it. With the confirm button focused on open, Enter therefore confirms synthesis, exactly like clicking it.

The dialog SHALL move focus to the confirm button («Синтезировать» / «Перегенерировать») once the first normalization request for the current text has settled and the button is enabled; while normalization is in flight the button is disabled and cannot take focus, so the claim waits for it to settle. When the confirm button stays blocked (an unreadable-character card in add mode), the dialog SHALL instead claim focus on the nearest enabled footer control — the «Редактировать» button stays reachable for fixing the text — and the arrow walk works from there. Focus is claimed once per settled state and only while nothing else in the dialog holds it, so a user walking the controls is never yanked back. From there the user can walk the footer controls with Arrow Left/Arrow Right (wrapping around, disabled controls skipped), and Tab/Shift+Tab keep the native focus order over the whole dialog.

Arrow Left/Arrow Right SHALL move focus between the footer controls (buttons, checkboxes, the switch) only while a footer control holds focus; elsewhere the arrows keep their native behavior and the dialog ignores them.

#### Scenario: Geometry resets on each open

- GIVEN the user previously moved and resized the dialog, then closed it
- WHEN the dialog is opened again
- THEN it reappears centered at 900×620, with edit mode off, "Read Now" on, and both checkboxes unchecked

#### Scenario: ESC cancels

- GIVEN the dialog is open
- WHEN the user presses ESC
- THEN the dialog closes and no entry is added to the queue

#### Scenario: Underlying UI stays interactive

- GIVEN the dialog is open over the main window
- WHEN the user clicks outside the dialog panel
- THEN the click reaches the underlying application (the container is click-through; only the panel itself captures pointer events)
#### Scenario: Enter confirms through the focused primary action

- GIVEN the dialog is open with focus on «Синтезировать» (the default on open) and the button enabled
- WHEN the user presses Enter
- THEN the dialog confirms exactly like clicking «Синтезировать» / «Перегенерировать», and the confirmation handler runs once

#### Scenario: Enter from the edit textarea does not confirm

- GIVEN the dialog is open in edit mode with the textarea focused
- WHEN the user presses Enter
- THEN no confirmation happens and the textarea keeps its native Enter behavior

#### Scenario: Enter does nothing while normalization is loading

- GIVEN the dialog is open and the debounced normalization is in flight (confirm disabled)
- WHEN the user presses Enter
- THEN no confirmation happens

#### Scenario: Focus lands on the confirm button on open

- GIVEN the dialog is open and normalization has settled (confirm enabled)
- WHEN the user looks at the dialog
- THEN the confirm button («Синтезировать» / «Перегенерировать») holds focus, and pressing Enter confirms without any click

#### Scenario: Arrow keys walk the footer controls

- GIVEN the dialog is open with focus on the confirm button
- WHEN the user presses ArrowLeft
- THEN focus moves to the footer control to its left («Редактировать», «Отмена», the checkboxes, the «Read Now» switch, …), wrapping around at the ends and skipping disabled controls; ArrowRight moves it back

#### Scenario: Arrow keys are inert outside the footer

- GIVEN the dialog is open with focus outside the footer controls (for example in the edit textarea)
- WHEN the user presses ArrowLeft or ArrowRight
- THEN focus does not move and the arrows keep their native behavior

#### Scenario: Enter on a focused non-primary button activates that button

- GIVEN the dialog is open with focus moved to «Отмена»
- WHEN the user presses Enter
- THEN the dialog cancels and no synthesis is started

#### Scenario: Space toggles a focused checkbox or switch

- GIVEN the dialog is open with focus on the «Read Now» switch or a checkbox
- WHEN the user presses Space
- THEN the control toggles and no synthesis is started

### Requirement: Side-by-side panes with live normalization

The dialog body SHALL show two panes: "Оригинал" (left) and "После нормализации" (right).

The left pane SHALL be a read-only scrollable `<pre>` by default; clicking "Редактировать" switches it to a `<Textarea>` with the current text. Every change to the text under consideration SHALL trigger re-normalization after a 300 ms debounce, except the first request of each dialog open, which SHALL fire immediately. The "first request of an open" budget SHALL reset on every open (including a re-open of the same mounted dialog), so the initial preview is never delayed by the edit debounce. The first request of an open SHALL read the text the dialog was opened with — the `text` prop — and SHALL NOT read the edited-text buffer unless the dialog is in edit mode, so a re-open carrying different text previews that new text at once.

The right pane SHALL show the normalized result from `commands.previewNormalize(text)`; while a normalization request is in flight it SHALL show a `<Loader>`, and on failure it SHALL show `"(ошибка нормализации: ...)"` inline. When the text is empty or whitespace-only, the right pane SHALL be empty and no request SHALL be issued.

When the result carries `unreadable`, the right pane SHALL show an error card instead of the normalized text: the character and its Unicode code point, the 1-based line and column of its first occurrence in the source text, and a one-line source snippet. The normalized text SHALL stay in dialog state, so an edit that removes the character returns the pane to the text without a stale error.

#### Scenario: Opening normalizes immediately

- GIVEN the dialog is opening with a non-empty clipboard text
- WHEN the dialog renders
- THEN `commands.previewNormalize` is called at once (no debounce wait) with the initial text, and the right pane updates with the result

#### Scenario: Re-open of the same dialog also normalizes immediately

- GIVEN the dialog was opened, then closed, and is opened again without remounting
- WHEN the dialog renders again
- THEN `commands.previewNormalize` is called at once for the new open, without waiting out the debounce

#### Scenario: Re-open with different text normalizes that text at once

- GIVEN the dialog was opened with one clipboard text, cancelled, and a different text was copied
- WHEN the dialog is opened again
- THEN `commands.previewNormalize` is called at once with the new text, the previous text is not sent first, and no second debounced request follows for the same open

#### Scenario: Edit re-normalizes with debounce

- GIVEN the dialog is open in edit mode and its initial preview request has completed
- WHEN the user types into the textarea and pauses for 300 ms
- THEN `commands.previewNormalize` is called once with the edited text and the right pane updates with the result

#### Scenario: Normalization error is shown inline

- GIVEN the dialog is open
- WHEN `commands.previewNormalize` rejects
- THEN the right pane shows `"(ошибка нормализации: <reason>)"` instead of a result

#### Scenario: Unreadable character replaces the normalized text

- GIVEN the active engine's probe reports an unreadable character for the normalized text
- WHEN the initial or debounced `previewNormalize` resolves
- THEN the right pane shows the error card with the character, its code point, the source line and column, and the snippet, and it shows no normalized text

### Requirement: Footer controls

In the Add/import mode the dialog footer SHALL contain:

| Control | Behavior |
|---------|----------|
| "Больше не показывать этот диалог" (Checkbox) | On synthesis, persists `preview_dialog_enabled: false` via `commands.updateConfig` (no threshold; disables the dialog globally) |
| "Синхронный скроллинг" (Checkbox) | Mirrors scrolling between the two panes by relative position, with ping-pong protection via `syncedTopRef`; checking it immediately aligns the right pane to the left pane's relative position |
| "Read Now" (Switch, default ON) | Passed as `playWhenReady` to `addTextEntry`; ON plays after `ready`, OFF only enqueues |
| "Отмена" (Button) | Closes the dialog without adding anything |
| "Редактировать" (Button) | Switches the left pane to edit mode; hidden while editing |
| "Синтезировать" (Button) | Confirms and synthesizes; disabled while normalization is loading and while the current result reports an unreadable character |

In the regeneration mode (see "Regeneration preview") the footer SHALL omit
the checkbox and the «Редактировать» button — they cannot apply to an
immutable entry — and the confirm button SHALL be labeled
«Перегенерировать»; the remaining controls stay. Because the stored text
cannot be edited in this mode, the unreadable-character card SHALL NOT disable
«Перегенерировать» — it warns about the characters the engine will drop, and
disabling the only action would leave the entry unregenerable.

#### Scenario: Synchronized scrolling mirrors position

- GIVEN "Синхронный скроллинг" is checked and both panes overflow
- WHEN the user scrolls the left pane to 50% of its range
- THEN the right pane scrolls to 50% of its own range, without echoing a scroll event back

#### Scenario: Enabling synchronized scrolling aligns the panes immediately

- GIVEN both panes overflow, synchronization is off, and the left pane is scrolled to 50% of its range
- WHEN the user checks "Синхронный скроллинг"
- THEN the right pane moves to 50% of its own range at once, without moving the left pane

#### Scenario: Unreadable text blocks synthesis

- GIVEN the right pane shows an unreadable-character error card
- WHEN the user looks at the footer
- THEN "Синтезировать" is disabled, and pressing it does not call `addTextEntry`

#### Scenario: Unreadable text does not block regeneration

- GIVEN the dialog runs in regeneration mode and the stored text contains a character the active engine lacks
- WHEN the right pane shows the error card
- THEN «Перегенерировать» stays enabled, and pressing it calls the regeneration handler

### Requirement: Synthesis confirmation

When "Синтезировать" is pressed in the Add/import mode, the system SHALL:

1. Use `editedText.trim()` when in edit mode, otherwise the original clipboard text; an empty edited result MUST fall back to the original text.
2. If "Больше не показывать этот диалог" is checked, call `commands.updateConfig({ preview_dialog_enabled: false })` and update the cached config in `AppShell`.
3. Close the dialog and call `commands.addTextEntry(finalText, playWhenReady)`, selecting the new entry and showing a confirmation notification.

Pressing Enter is equivalent to pressing the confirm button: it runs the same confirmation path (see "Floating non-modal window" for when Enter confirms).

The preview dialog SHALL be the only place in the UI where the user can edit source text before synthesis; after confirmation the text is stored as the entry's immutable `original_text`. The regeneration confirm is governed by "Regeneration preview" — it re-runs synthesis for the stored `original_text` instead of creating an entry.

#### Scenario: Edited text is synthesized

- GIVEN the user edited the text and left "Read Now" ON
- WHEN the user clicks "Синтезировать"
- THEN the dialog closes, `addTextEntry` receives the trimmed edited text with `playWhenReady = true`, and the new entry becomes selected

#### Scenario: Opt-out persists

- GIVEN "Больше не показывать этот диалог" is checked
- WHEN the user clicks "Синтезировать"
- THEN `commands.updateConfig({ preview_dialog_enabled: false })` is issued, and the next Add click skips the dialog

#### Scenario: Enter confirms with the same payload as the button

- GIVEN the dialog is open in add mode with the confirm button enabled
- WHEN the user presses Enter
- THEN the confirmation runs with the same final text, skip flag, play-when-ready state, and source format as a click on "Синтезировать"

### Requirement: preview_normalize backend command

The system SHALL expose a Tauri command `preview_normalize` (`src-tauri/src/commands/mod.rs`) that runs the normalization pipeline on the given text inside `tokio::task::spawn_blocking` (the pipeline is CPU-bound and must not block the tokio reactor) and returns `PreviewNormalizeResult { normalized, unreadable }`.

```rust
#[derive(Debug, Serialize)]
pub struct PreviewNormalizeResult {
    pub normalized: String,
    pub unreadable: Option<UnreadableCharacter>,
}

#[derive(Debug, Serialize)]
pub struct UnreadableCharacter {
    pub character: String,
    pub codepoint: u32,
    pub char_index: usize,
    pub source_line: usize,
    pub source_column: usize,
    pub source_snippet: String,
    pub engine: &'static str,
}
```

`unreadable` SHALL be `null` when the active engine's probe answers `Readable` or `Unknown` (the model is busy or not loaded, or the engine has no alphabet). Otherwise the command SHALL ask the active engine for the first character its text frontend would drop, map that character's character index through the pipeline's character mapping to the original text, and report the 1-based line and column plus a bounded snippet of the source line.

The command MUST NOT touch storage: previewing creates no `TextEntry`, so preview drafts never appear in the queue. The character mapping SHALL NOT be returned as a field — it is used only to locate the character.

#### Scenario: Preview without side effects

- GIVEN the dialog requested a preview for some text
- WHEN `preview_normalize` completes
- THEN the response carries the normalized string and `unreadable: null`, and the history file and audio cache are unchanged

#### Scenario: Frontend contract

- GIVEN the frontend wrapper `commands.previewNormalize(text)` in `src/lib/tauri.ts`
- WHEN it invokes the backend
- THEN it calls `tauriInvoke('preview_normalize', { text })` and resolves to `PreviewNormalizeResult`

#### Scenario: Preview reports an unreadable character

- GIVEN the active engine is warm and its alphabet lacks `|`
- WHEN `preview_normalize` normalizes a text with `|` on its third line
- THEN the response carries `unreadable.character = "|"`, `codepoint = 124`, `source_line = 3`, a 1-based `source_column`, and the third source line as `source_snippet`

### Requirement: preview_dialog_enabled configuration

The system SHALL store the dialog gate as `preview_dialog_enabled: boolean` in `UIConfig`, defaulting to `true`. It SHALL be changeable in two ways: the Settings dialog toggle "Показывать диалог предпросмотра перед синтезом", and the in-dialog "Больше не показывать этот диалог" checkbox (which only ever sets it to `false`; re-enabling requires the Settings toggle).

#### Scenario: Restore via Settings

- GIVEN the dialog was disabled via its own checkbox
- WHEN the user enables "Показывать диалог предпросмотра перед синтезом" in Settings and saves
- THEN the next Add click opens the preview dialog again

### Requirement: Source format selection

The Add/import dialog SHALL provide a source-format selector with the
values `auto` (the default), `plain`, `markdown`, and `html`. The `auto`
value SHALL be selected when the dialog opens from a clipboard flow; an
opening from an import SHALL preselect the routed format instead
(text-import spec, "Import format routing"), and every opening allows
switching to any value including the auto mode. The `auto` label SHALL
show the format currently detected for the text under consideration
(e.g. «Авто (HTML)»), and the detection SHALL re-run whenever the text
changes — including while the user edits it. The regeneration dialog
SHALL NOT show the selector: its preview is the plain pipeline over the
stored `original_text` (see "Regeneration preview").

The effective source format is the explicitly chosen value when the selector
is not in the auto mode, and the detected format when it is. The effective
format controls both the right preview pane and what happens when
"Синтезировать" is pressed:

- `plain` / `markdown`: the (original or edited) text is ingested unchanged
  and that value SHALL be persisted as the entry's immutable source `format`.
- `html`: the text SHALL be treated as HTML markup — sanitized and
  extracted on the frontend (`sanitizeHtml` + `extractTextForTts`) — and
  the entry SHALL be created with `format: "html"`, the extracted text as
  `original_text`, and the sanitized markup as `html_source`. If extraction
  yields no readable text, the outcome depends on how the `html` effective
  format came about:
  - the dialog was opened from an **auto-detected** HTML clipboard flavor
    and a plain flavor was carried along → the system SHALL fall back to
    ingesting the plain text (the same rule as the ungated direct path);
  - otherwise (an explicit selector choice, or no plain flavor on the
    clipboard) → the system SHALL reject ingestion with a red error
    notification and create no entry.

The selector chooses the source format only; it SHALL NOT choose the
viewer's display mode. The entry's rendered/verbatim choice is stored
separately in `display_mode` (text-display spec, "Display mode switching"),
and the viewer derives its allowed views from the persisted `format`.

The right preview pane SHALL reflect the effective format: with `html` it
shows the normalization of the extracted text (what will actually be
narrated); with `plain` / `markdown` it shows the normalization of the text
as-is. Changing the selector or — in the auto mode — the text SHALL
re-trigger the debounced preview.

#### Scenario: Auto is the default and shows the detection

- GIVEN the dialog opens with plain technical prose
- WHEN the user looks at the source-format selector
- THEN it shows the auto mode with the detected format in its label
  (e.g. «Авто (Plain)»), and no explicit format is selected

#### Scenario: Auto re-detects after an edit

- GIVEN the dialog is open in edit mode with the auto mode selected and
  plain text
- WHEN the user replaces the text with an HTML fragment carrying three or
  more tags
- THEN the selector's label switches to the detected `html` and the right
  pane (after the debounce) shows the normalization of the extracted text

#### Scenario: Explicit choice overrides detection

- GIVEN the dialog is open with text detected as `markdown`
- WHEN the user explicitly selects `plain` and presses "Синтезировать"
- THEN the text is ingested unchanged with `format: "plain"` — detection
  plays no further role

#### Scenario: HTML markup picked explicitly

- GIVEN the dialog is open with raw HTML markup as text and `html` selected
- WHEN the user presses "Синтезировать"
- THEN the entry is created with `format: "html"`, extracted plain text as
  `original_text`, and the sanitized markup as `html_source`, and synthesis
  narrates the extracted text (no tags or attributes)

#### Scenario: HTML choice with no extractable text

- GIVEN the dialog was opened with plain text, the user explicitly selected
  `html`, and the text is markup that yields no readable text (e.g. only
  excluded elements)
- WHEN the user presses "Синтезировать"
- THEN a red error notification is shown and no entry is created

#### Scenario: Auto-detected HTML with no extractable text falls back to plain

- GIVEN the dialog was opened from an auto-detected HTML clipboard flavor
  (effective format `html`, plain flavor carried), and the markup is chrome
  that yields no readable text while the plain flavor has content
- WHEN the user presses "Синтезировать" without changing the selector
- THEN the plain clipboard text is ingested as a normal entry and no error
  is shown

#### Scenario: Markdown choice persists the source format

- GIVEN the dialog is open and `markdown` is the effective format
- WHEN the user presses "Синтезировать"
- THEN the entry is created with the text unchanged and `format:
  "markdown"` persisted, so the viewer offers the markdown rendered view and
  the verbatim view

#### Scenario: Preview follows the selector

- GIVEN the dialog is open with raw HTML markup as text
- WHEN the user switches the selector from `markdown` to `html`
- THEN the right pane updates (after the debounce) to the normalization of
  the text extracted from the markup instead of the normalization of
  the raw markup

### Requirement: Source format auto-detection

The system SHALL classify text into a source format (`plain`, `markdown`, or
`html`) from content signals only, without any configuration or user input:

- `html` — when the trimmed text starts with a `<!DOCTYPE html` or `<html`
  prefix (case-insensitive), or when, after trimming whitespace and
  zero-width characters (`U+200B`–`U+200D`, `U+FEFF`) at both ends, it
  **starts with a well-formed tag AND ends with a well-formed tag** (an
  angle-bracket construct that opens with `<` or `</` followed by a letter,
  may carry attributes, and closes with `>`). Markup is delimited by tags:
  placeholder-like fragments buried in prose never satisfy both boundaries.
- `markdown` — when the text carries at least one **strong structural signal**:
  an ATX heading line (`#`–`######` followed by a space), a fenced code block
  delimiter (``` ``` ```` or `~~~`) on its own line, three or more list-item
  lines (starting with `-`, `*`, `+`, or a numbered `1.`-style marker), two or
  more inline links (`[text](target)`), or a LaTeX math span recognized by the
  Markdown renderer (text-display spec, "LaTeX math rendering"): inline
  `\(...\)` or a guarded, marker-bearing `$...$`, or display `\[...\]` or
  `$$...$$`, with the span on one line.
- `plain` — otherwise, and always for empty or whitespace-only text.

The classification SHALL be conservative on the `html` side, because reading
markup aloud is the costlier mistake than under-detecting it: technical prose
with angle brackets (`a < b`, `x -> y`, C++ includes), single generic
parameters (`<T>`), or stray tag-looking fragments in an otherwise plain
text SHALL NOT classify as `html` — such texts do not both start and end
with a tag.

#### Scenario: Full HTML document is detected

- WHEN the text starts with `<!DOCTYPE html>` (or `<html`) and contains markup
- THEN the detected format is `html`

#### Scenario: Full HTML document stays html despite heading-like lines

- GIVEN a text starting with `<!DOCTYPE html>` whose body contains a line
  like `# notes` inside markup
- WHEN the format is detected
- THEN the detected format is `html` — the document prefix outranks the
  markdown signals

#### Scenario: Markup fragment with several tags is detected

- GIVEN the text is not a full document but both starts and ends with
  well-formed tags (e.g. `<p>Первый</p><p>Второй</p><b>третий</b>`)
- WHEN the format is detected
- THEN the detected format is `html`

#### Scenario: Bare tag-pair snippet is detected

- GIVEN a text consisting of a single tag pair with content (e.g.
  `<b>жирным</b>`)
- WHEN the format is detected
- THEN the detected format is `html` — both boundaries are tags

#### Scenario: Changelog-style prose with placeholder fragments stays markdown

- GIVEN a changelog-style document: an ATX heading (`# Changelog`), several
  list-item lines, and fragments such as `` `<type>(<module>): <desc>` ``
  and `` `<UnlistenFn>` ``
- WHEN the format is detected
- THEN the detected format is `markdown` — the text neither starts nor ends
  with a tag, so the markdown structure decides

#### Scenario: Text starting with a tag but not ending with one stays non-html

- GIVEN a text that starts with a tag-like construct but ends with ordinary
  text (e.g. `<T> get_user_data()` or an unclosed fragment
  `<p>раз\n<p>два\n<p>три`)
- WHEN the format is detected
- THEN the detected format is NOT `html` — the end boundary is not a tag

#### Scenario: Angle-bracket prose stays plain

- GIVEN the text is technical prose such as `if a < b && c > d` or
  `Vec<T> get_user_data()`
- WHEN the format is detected
- THEN the detected format is `plain`

#### Scenario: Single stray tag-looking fragment stays plain

- GIVEN a plain paragraph that contains exactly one tag-looking fragment
  (e.g. `<cmath>` in `подключите <cmath> для std::sqrt`)
- WHEN the format is detected
- THEN the detected format is `plain`

#### Scenario: Markdown structural signals are detected

- GIVEN a text with an ATX heading, or a fenced code block, or three or more
  list-item lines, or two or more inline links
- WHEN the format is detected
- THEN the detected format is `markdown`

#### Scenario: LaTeX math is detected as markdown

- GIVEN an otherwise plain text containing one recognized LaTeX math span
  (`\(a + b\)`, guarded `$a^2$`, display `\[a = b\]` or `$$a = b$$`) and no
  other structural signal
- WHEN the format is detected
- THEN the detected format is `markdown`

#### Scenario: Math-like dollars without the Markdown guards stay plain

- GIVEN otherwise plain text with a markerless `$a \cdot b$` span and a display
  pair separated by a line break
- WHEN the format is detected
- THEN the detected format is `plain`

#### Scenario: Sparse markdown-looking decoration stays plain

- GIVEN a plain paragraph where a single line happens to start with `-` and no
  other structural signal exists
- WHEN the format is detected
- THEN the detected format is `plain`

#### Scenario: Empty text classifies as plain

- GIVEN the text is empty or whitespace-only
- WHEN the format is detected
- THEN the detected format is `plain`

### Requirement: Normalization explainer

The dialog SHALL show, on every open, a short explainer line (one–two
sentences, localized) between the header and the panes stating in user terms
what normalization is and what the two panes are: RuVox rewrites technical
text (English identifiers, abbreviations, numbers, URLs, operators, code) so
the speech engine can narrate it in Russian; the left pane is the source and
the right pane is what will actually be spoken. The line SHALL NOT displace
or obscure any existing control; the dialog's minimum size and layout stay
as specified elsewhere.

The header SHALL also carry a small help affordance (an icon button) with a
click-toggled popover containing the fuller explanation: what categories get
rewritten, what the source-format selector (Авто / Обычный текст / Markdown / HTML) controls, and that fenced code block narration follows the code
block narration setting from Settings — «Кратко» replaces each block with a
brief marker sentence («далее следует пример кода на <язык>»), «Читать
полностью» reads identifiers and operators out loud; Mermaid blocks always
become the «Тут мермэйд диаграмма» marker. The popover copy SHALL NOT
mention any in-text directives. The popover SHALL include a link that opens
the README's normalization section in the system browser. The affordance
MUST NOT intercept the header's drag behavior: dragging by the icon area is
not required, but clicking it SHALL toggle the popover, not move or resize
the window, and the icon SHALL expose an accessible name (aria-label).

Both the explainer line and the tooltip copy SHALL come from the i18n
dictionaries (`preview.explain.*` keys), Russian and English.

#### Scenario: Explainer is visible on open

- GIVEN `preview_dialog_enabled` is `true` and the user opens the Add flow
- WHEN the preview dialog appears
- THEN a short explainer line about what normalization does is visible
  between the header and the panes, and the existing controls are all
  reachable

#### Scenario: Help affordance shows details and opens the README

- GIVEN the preview dialog is open
- WHEN the user activates the header help icon and then activates the link in
  its popover
- THEN a fuller explanation (rewritten categories, source-format selector,
  code-block narration) is shown, and the system browser opens the README's
  normalization section; the dialog state is unchanged

#### Scenario: Copy is localized

- GIVEN the UI language is `ru` or `en`
- WHEN the dialog is open
- THEN both the explainer line and the popover text are rendered in the
  active language from the `preview.explain.*` i18n keys

### Requirement: Regeneration preview
The «Перегенерировать аудио» queue context-menu action SHALL open the preview
dialog pre-filled with the entry's `original_text` before any audio is
touched. The right pane SHALL show the normalization the regeneration will
narrate: the plain pipeline over `original_text` as-is — no source-format
detection and no HTML extraction, because a stored entry's `original_text` is
already synthesis-ready (HTML-ingested entries store the extracted text).

In regeneration mode the dialog SHALL hide the controls that do not apply:

- «Редактировать» — the entry's `original_text` is immutable after creation;
- the source-format selector — regeneration does not consult it;
- «Больше не показывать этот диалог» — that gate belongs to the Add flow and
  MUST NOT disable the regeneration preview.

The «Read Now» switch, the synchronized-scrolling checkbox, «Отмена», and the
confirm button remain. The confirm button SHALL be labeled
«Перегенерировать».

Confirming SHALL close the dialog and invoke `regenerate_entry` with the
entry id and the switch state; the command owns the delete-then-synthesize
sequence, so the old audio is deleted only after confirmation. Cancelling —
via the «Отмена» button, ESC, or the header close icon — SHALL leave the
entry, its audio, and its status completely untouched. The blue
«перегенерация» notification SHALL appear only after confirmation.

The context-menu item stays disabled for `processing` entries (the backend
rejects their regeneration).

Only one preview dialog may be open at a time: opening the regeneration
preview closes the Add-flow preview if it was open, and an Add/import
opening closes the regeneration preview — the non-modal floating windows
must never stack with their window-level ESC handlers doubled up.

#### Scenario: Regenerate opens the preview instead of synthesizing

- GIVEN a `ready` entry whose normalization the user wants to inspect
- WHEN the user picks «Перегенерировать аудио» in the queue context menu
- THEN the preview dialog opens pre-filled with the entry's `original_text`,
  the right pane shows its normalization, and the old audio still exists

#### Scenario: Cancel keeps the existing audio

- GIVEN the regeneration preview is open for a `ready` entry
- WHEN the user presses ESC (or «Отмена», or the close icon)
- THEN the dialog closes, the entry keeps its audio, status, and timestamps,
  and no notification is shown

#### Scenario: Confirm regenerates

- GIVEN the regeneration preview is open with «Read Now» off
- WHEN the user presses «Перегенерировать»
- THEN the dialog closes, `regenerate_entry` is invoked with
  `play_when_ready: false`, and the blue «перегенерация» notification appears
  while the entry re-runs synthesis

#### Scenario: Regeneration mode hides inapplicable controls

- GIVEN the regeneration preview is open
- WHEN the user looks at the dialog
- THEN «Редактировать», the source-format selector, and «Больше не
  показывать этот диалог» are absent, while «Read Now», «Синхронный
  скроллинг», «Отмена», and «Перегенерировать» are present

#### Scenario: Preview shows the stored text without re-extraction

- GIVEN an HTML-ingested entry (its `original_text` is the extracted TTS
  text, `html_source` the sanitized markup)
- WHEN the regeneration preview opens
- THEN the left pane shows `original_text` and the right pane shows the
  normalization of that text — the markup is not extracted again

#### Scenario: Error entry can be regenerated through the preview

- GIVEN an `error` entry
- WHEN the user picks «Перегенерировать аудио»
- THEN the preview dialog opens, and confirming re-runs synthesis for the
  entry

#### Scenario: Previews are mutually exclusive

- GIVEN the Add-flow preview dialog is open (the dialog is non-modal, the
  queue underneath stays interactive)
- WHEN the user picks «Перегенерировать аудио»
- THEN the Add-flow preview closes and only the regeneration preview is
  shown — the two floating windows never stack, and ESC closes exactly one
  dialog

### Requirement: Quick-add to dictionary from preview

The preview dialog SHALL offer a "В словарь" action, enabled only while the
current text selection in either pane is exactly one valid source token as
defined by "Dictionary entry semantics" in the user-dictionary spec. Activating
it SHALL open the dictionary editor with the add form prefilled: `from` set to
the selected token, `to` empty. Selections that are not a single valid token
SHALL leave the action disabled with a hint explaining what a valid token is.

#### Scenario: Latin word selection enables the action

- GIVEN the preview shows "Ivanov" in the original pane
- WHEN the user selects exactly "Ivanov"
- THEN the "В словарь" action becomes enabled and opens the editor with
  from "Ivanov" and an empty spoken form

#### Scenario: Russian word selection enables the action

- GIVEN the preview shows "замок" in the normalized pane
- WHEN the user selects exactly "замок"
- THEN the "В словарь" action becomes enabled and opens the editor with
  from "замок" and an empty spoken form

#### Scenario: Multi-word selection keeps the action disabled

- GIVEN the preview shows "docker compose"
- WHEN the user selects the whole phrase
- THEN the "В словарь" action stays disabled with the hint explaining that a
  token is one word

### Requirement: Unreadable-text report actions

The unreadable-character error card SHALL offer two actions as buttons:

| Action | Behavior |
|--------|----------|
| «Скопировать промпт ошибки» | Calls `commands.savePreviewSource(currentSourceText)`, composes a plain-text English bug prompt from the result, writes it to the clipboard via the clipboard-manager plugin, and shows a confirmation notification |
| «Сообщить об ошибке» | Opens `https://github.com/xilec/RuVox/issues/new` with the issue `title` and `body` prefilled from the same facts; the source text is inlined into the body when the built URL fits the length budget, otherwise the body names the saved report file and asks the reporter to attach it |

The prompt SHALL carry the engine's English name and kind, the character with its
code point, the 1-based source line and column, the source snippet, the absolute
path of the dumped report file, and one line asking the reporter to attach that
file. The prefilled issue body SHALL carry the engine, the character, the
position and the snippet as Markdown; the absolute path of the report file
appears in the body only in the file branch below.

«Сообщить об ошибке» SHALL build the URL with the previewed source text in a
`## Source text` section as a fenced code block and SHALL use that URL when its
length does not exceed 6000 characters — GitHub rejects a new-issue request line
of about 7 KB, and percent-encoding inflates Cyrillic sixfold. In that branch the
action SHALL NOT write a report file.

When the URL with the inlined source exceeds the budget, the action SHALL save
the source through `commands.savePreviewSource`, build the body with the saved
file's absolute path and one line asking the reporter to attach that file, open
the form, and show a notification naming the path with a «Показать файл» action
that reveals the saved file in the platform file manager with the file selected
through `commands.revealPath`.
The notification SHALL stay open until dismissed or until the reveal succeeds.
The issue body SHALL NOT state that a file is already attached.

If opening the inlined form fails, the action SHALL fall through to the file
branch — save the source, open the form that names the path, and show the attach
hint — instead of leaving the reporter with an error and no source.

#### Scenario: Report upstream

- GIVEN the error card is visible for a source text whose issue URL stays within the budget
- WHEN the user clicks «Сообщить об ошибке»
- THEN the upstream form opens with the source text in a fenced block in its body, and no report file is written

#### Scenario: Long source is saved and the form names the file

- GIVEN the error card is visible for a source text whose inlined issue URL would exceed the budget
- WHEN the user clicks «Сообщить об ошибке»
- THEN the app saves the source to `bug-reports/`, opens the form with the file path and an attach instruction in the body, and shows a notification naming the path with «Показать файл»

#### Scenario: A form that cannot open still saves the source

- GIVEN the error card is visible for a source text whose issue URL stays within the budget
- WHEN the browser refuses the prefilled form
- THEN the app saves the source to `bug-reports/`, opens the form with the file path and an attach instruction, and shows the attach hint

#### Scenario: Reveal action selects the file

- GIVEN the attach notification is visible
- WHEN the user clicks «Показать файл»
- THEN the platform file manager opens with the saved report file selected and the notification closes

#### Scenario: The report never claims a missing attachment

- GIVEN the error card is visible for a source text that does not fit the URL budget
- WHEN the issue form opens
- THEN its body asks the reporter to attach the saved file and does not state that a file is already attached

#### Scenario: Copy the bug prompt

- GIVEN the error card is visible for a text with an unreadable character
- WHEN the user clicks «Скопировать промпт ошибки»
- THEN the backend writes the current source text to a report file, the clipboard receives the prompt containing the character, its position and that file path, and a confirmation notification appears

