# Delta: html-ingestion

## MODIFIED Requirements

### Requirement: HTML clipboard detection

When the user pastes into the main window (`Ctrl+V`), the system SHALL read
the `text/html` flavor from the paste event's clipboard data. If it is
non-empty, the entry SHALL be created through the HTML ingestion path;
otherwise the system SHALL use the plain-text flavor and the existing plain
ingestion path. The tray "Add" path SHALL keep using the plain-text flavor
only.

A `Ctrl+V` paste SHALL validate before it ingests, whichever flavor it uses:
the text that would be synthesized (the extracted text for an HTML flavor,
the plain flavor otherwise) SHALL be run through the active engine's
readability probe (`commands.preview_normalize`) first, and a reported
unreadable character SHALL block the ingestion behind the paste-error modal
(preview-dialog spec, "Add flow gating") instead of creating an entry.
`Ctrl+Shift+V` SHALL run the same flavors through the gated Add flow instead.

The Add-button flow SHALL make a best-effort attempt to read `text/html`
from the system clipboard. What happens next depends on the preview gate
(`preview_dialog_enabled`, see the preview-dialog spec):

- Preview **disabled**: a non-empty HTML flavor SHALL be ingested through
  the HTML path directly (plain-text fallback when extraction yields no
  readable text); otherwise the plugin `readText` result is used as today.
- Preview **enabled**: the HTML flavor SHALL NOT create an entry directly —
  the raw markup is handed to the preview dialog with the source-format
  selector pre-set to `html`, and ingestion happens on dialog confirmation.

#### Scenario: Paste with HTML flavor
- GIVEN the clipboard holds `text/html` copied from a browser
- WHEN the user presses `Ctrl+V` in the main window
- THEN the extracted text passes the readability probe and an entry is
  created through the HTML ingestion path with `format: "html"`

#### Scenario: Paste without HTML flavor
- GIVEN the clipboard holds only plain text
- WHEN the user presses `Ctrl+V` in the main window
- THEN the entry is created exactly as by the existing plain-text path, once
  the plain text passes the readability probe

#### Scenario: Paste of unreadable text is refused
- GIVEN the clipboard holds text the active engine cannot read
- WHEN the user presses `Ctrl+V` in the main window
- THEN no entry is created and the paste-error modal names the unreadable
  character

#### Scenario: Shift-paste with HTML flavor and preview enabled
- GIVEN the clipboard holds `text/html` and `preview_dialog_enabled` is `true`
- WHEN the user presses `Ctrl+Shift+V` in the main window
- THEN no entry is created yet; the preview dialog opens with the raw HTML
  markup

#### Scenario: Add button without HTML access
- GIVEN the webview cannot read `text/html` from the system clipboard
- WHEN the user clicks the Add button
- THEN the entry is created from the plugin `readText` result as today

#### Scenario: Add button with HTML flavor and preview enabled
- GIVEN the clipboard holds `text/html` and `preview_dialog_enabled` is `true`
- WHEN the user clicks the Add button
- THEN no entry is created yet; the preview dialog opens with the raw HTML
  markup and the source-format selector set to `html`