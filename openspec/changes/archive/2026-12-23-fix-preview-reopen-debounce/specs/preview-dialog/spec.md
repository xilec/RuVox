## MODIFIED Requirements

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