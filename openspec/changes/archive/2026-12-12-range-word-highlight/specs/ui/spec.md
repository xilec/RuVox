# Delta: ui

## MODIFIED Requirements

### Requirement: Text viewer rendering

The system SHALL display the selected entry's `original_text` read-only in `src/components/TextViewer.tsx`, offering the views defined by the `text-display` capability's «Display mode switching» requirement: the rendered view of the entry's source format (Markdown or HTML) and the verbatim «Исходный» view, with no switch rendered for a plain source.

Markdown mode SHALL render via `markdown-it` with a custom rule wrapping inline tokens in `<span data-orig-start data-orig-end>` anchors for word highlighting, and SHALL render mermaid code blocks with `mermaid.run()`; clicking a rendered mermaid diagram SHALL open it zoomed in a modal. HTML mode SHALL sanitize with `DOMPurify.sanitize()` and apply highlight.js code highlighting.

During playback the viewer SHALL highlight the currently spoken word: timestamps are fetched via `commands.getTimestamps`, cached in refs, and the active word is located by binary search (`findActiveTimestamp`) over an index built once per content generation, then painted through the `CSS.highlights` registry (with a class-on-anchor fallback when the API is unavailable) — with no re-renders per position tick. Highlighting SHALL be cleared on stop/finish, on `playback_started` and on unmount, preserved on pause, and SHALL work in HTML mode as well.

Editing the text of an existing entry in the UI MUST NOT be supported; corrections require deleting the entry and re-adding it (see the preview-dialog capability).

#### Scenario: Word follows narration

- GIVEN a ready entry is selected and playing in Markdown mode
- WHEN `playback_position` events arrive
- THEN the word matching the current position is painted through the highlight registry with `--ruvox-highlight-bg`, and the highlight moves forward without React re-renders

#### Scenario: Highlight survives pause

- GIVEN a word is highlighted during playback
- WHEN the user pauses
- THEN the highlight remains visible; it is cleared only on stop or finish
