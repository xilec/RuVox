## MODIFIED Requirements

### Requirement: Side-by-side panes with live normalization

The dialog body SHALL show two panes: "Оригинал" (left) and "После нормализации" (right).

The left pane SHALL be a read-only scrollable `<pre>` by default; clicking "Редактировать" switches it to a `<Textarea>` with the current text. Every change to the text under consideration SHALL trigger re-normalization after a 1000 ms debounce.

The right pane SHALL show the normalized result from `commands.previewNormalize(text)`; while a normalization request is in flight it SHALL show a `<Loader>`, and on failure it SHALL show `"(ошибка нормализации: ...)"` inline. When the text is empty or whitespace-only, the right pane SHALL be empty and no request SHALL be issued.

When the result carries `unreadable`, the right pane SHALL show an error card instead of the normalized text: the character and its Unicode code point, the 1-based line and column of its first occurrence in the source text, and a one-line source snippet. The normalized text SHALL stay in dialog state, so an edit that removes the character returns the pane to the text without a stale error.

#### Scenario: Edit re-normalizes with debounce

- GIVEN the dialog is open in edit mode
- WHEN the user types into the textarea and pauses for 1 second
- THEN `commands.previewNormalize` is called once with the edited text and the right pane updates with the result

#### Scenario: Normalization error is shown inline

- GIVEN the dialog is open
- WHEN `commands.previewNormalize` rejects
- THEN the right pane shows `"(ошибка нормализации: <reason>)"` instead of a result

#### Scenario: Unreadable character replaces the normalized text

- GIVEN the active engine's probe reports an unreadable character for the normalized text
- WHEN the debounced `previewNormalize` resolves
- THEN the right pane shows the error card with the character, its code point, the source line and column, and the snippet, and it shows no normalized text

### Requirement: Footer controls

In the Add/import mode the dialog footer SHALL contain:

| Control | Behavior |
|---------|----------|
| "Больше не показывать этот диалог" (Checkbox) | On synthesis, persists `preview_dialog_enabled: false` via `commands.updateConfig` (no threshold; disables the dialog globally) |
| "Синхронный скроллинг" (Checkbox) | Mirrors scrolling between the two panes by relative position, with ping-pong protection via `syncingRef` |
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

#### Scenario: Unreadable text blocks synthesis

- GIVEN the right pane shows an unreadable-character error card
- WHEN the user looks at the footer
- THEN "Синтезировать" is disabled, and pressing it does not call `addTextEntry`

#### Scenario: Unreadable text does not block regeneration

- GIVEN the dialog runs in regeneration mode and the stored text contains a character the active engine lacks
- WHEN the right pane shows the error card
- THEN «Перегенерировать» stays enabled, and pressing it calls the regeneration handler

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

`unreadable` SHALL be `null` when the active engine's probe answers `Readable` or `Unknown` (the model is busy or not loaded, or the engine has no alphabet: Piper, the Python sidecar). Otherwise the command SHALL ask the active engine for the first character its text frontend would drop, map that character's character index through the pipeline's character mapping to the original text, and report the 1-based line and column plus a bounded snippet of the source line.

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

## ADDED Requirements

### Requirement: Unreadable-text report actions

The unreadable-character error card SHALL offer two actions as buttons:

| Action | Behavior |
|--------|----------|
| «Скопировать промпт ошибки» | Calls `commands.savePreviewSource(currentSourceText)`, composes a plain-text English bug prompt from the result, writes it to the clipboard via the clipboard-manager plugin, and shows a confirmation notification |
| «Сообщить об ошибке» | Opens `https://github.com/xilec/RuVox/issues/new` with the issue `title` and `body` prefilled from the same facts (the file is attached by hand) |

The prompt SHALL carry the engine's English name and kind, the character with its
code point, the 1-based source line and column, the source snippet, the absolute
path of the dumped report file, and one line asking the reporter to attach that
file. The prefilled issue body SHALL carry the same facts as Markdown.

#### Scenario: Copy the bug prompt

- GIVEN the error card is visible for a text with an unreadable character
- WHEN the user clicks «Скопировать промпт ошибки»
- THEN the backend writes the current source text to a report file, the clipboard receives the prompt containing the character, its position and that file path, and a confirmation notification appears

#### Scenario: Report upstream

- GIVEN the error card is visible for a text with an unreadable character
- WHEN the user clicks «Сообщить об ошибке»
- THEN the system opens the upstream new-issue form with the character, position and engine prefilled in the title and body
