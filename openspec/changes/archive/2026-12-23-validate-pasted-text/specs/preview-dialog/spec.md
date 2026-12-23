# Delta: preview-dialog

## MODIFIED Requirements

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