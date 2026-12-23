# Delta: preview-dialog — Enter confirms synthesis

## MODIFIED Requirements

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