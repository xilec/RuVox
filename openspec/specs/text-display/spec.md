# Text Display Specification

## Purpose

Covers how the selected entry's original text is displayed in the
`TextViewer`: the rendered view of the entry's source format (markdown or
HTML) and the verbatim view («Исходный»), markdown rendering with
word-position spans, HTML sanitization, and mermaid diagram rendering
including theme sync and click-to-zoom. The source format is resolved when
the entry is ingested and clamped at render time.
## Requirements
### Requirement: Display mode switching

The `TextViewer` SHALL derive the offered views from the entry's source
format and SHALL NOT offer a view that reinterprets the text as another
format. The source format is resolved as follows: a stored `html_source`
means `html`; an explicit `format` of `markdown` or `plain` is used as
recorded; a `null` format (older builds, the tray ingestion path) and a
stored `html` without markup fall back to content detection
(`detectFormat(original_text)`). A stored `html` without `html_source` is
not trusted on its own: HTML ingestion always stores the markup, so such a
value came from a path that recorded the detection result without keeping
the markup (the dialog-less Add path). Detection remains authoritative
there and may yield `html` again; the viewer then renders `original_text`
through the sanitized HTML path instead of treating the state as
impossible. A stale `format` that contradicts the derived source (the old
viewer toggle wrote its display choice into `format`) SHALL be clamped at
render time; no data migration is performed.

The allowed views are:

- `markdown` → the rendered markdown view (`Markdown`, the default) and the
  verbatim view («Исходный»);
- `html` → the rendered HTML view (`HTML`, the default) and the verbatim
  view («Исходный»);
- `plain` → only the verbatim view, and the `SegmentedControl` SHALL NOT be
  rendered for such an entry.

Switching views SHALL re-render the same original text instantly and SHALL
persist the choice in the entry's `display_mode` via
`set_entry_display_mode`; it SHALL NOT change the source `format`. When an
entry is selected, the viewer SHALL restore its persisted `display_mode`;
an entry without one SHALL show the default view of its source format. The
persisted choice is display-only: it does not change the stored text, audio,
or timestamps.

The rendered HTML view SHALL use the stored `html_source`. An entry whose
HTML source was inferred from content (a legacy entry or a stored `format:
"html"` without markup) has no stored markup and SHALL render its
`original_text` as the fallback, sanitized through the same HTML path. A
plain source SHALL render `original_text` verbatim even when a stale
`display_mode: "rendered"` is stored.

The labels SHALL come from the translation catalog: the rendered option
names its format (`Markdown` / `HTML`), the verbatim option reads
«Исходный» (EN: "Raw").

#### Scenario: Markdown entry offers only the markdown views

- GIVEN an entry whose source format is `markdown`
- WHEN the entry is selected in the viewer
- THEN the `SegmentedControl` offers `Markdown` and «Исходный», no `HTML`
  option is present, and the text renders in markdown mode by default

#### Scenario: Switch display mode

- GIVEN a markdown entry displayed in the rendered view
- WHEN the user selects «Исходный»
- THEN the markup characters are shown literally and
  `set_entry_display_mode` persists `"plain"` on the entry, while `format`
  stays `"markdown"`

#### Scenario: HTML entry offers only the HTML views

- GIVEN an entry whose source format is `html` with a stored `html_source`
- WHEN the entry is selected
- THEN the `SegmentedControl` offers `HTML` and «Исходный», and the rendered
  view uses the stored `html_source`

#### Scenario: Plain entry has no switch

- GIVEN an entry whose source format is `plain`
- WHEN the entry is selected
- THEN no `SegmentedControl` is rendered and the text is displayed verbatim
  (markup visible)

#### Scenario: Selection restores the saved mode

- GIVEN an entry persisted with `display_mode: "plain"`
- WHEN the user selects that entry in the queue
- THEN the `SegmentedControl` shows «Исходный» and the text renders verbatim

#### Scenario: Entry without a saved mode uses the default

- GIVEN a markdown entry with `display_mode: null`
- WHEN the user selects that entry
- THEN the rendered markdown view is shown

#### Scenario: Legacy entry without a source format

- GIVEN an entry with `format: null` and no `html_source`
- WHEN the viewer derives its source
- THEN the source is `detectFormat(original_text)`: a markdown-signalled
  text gets `Markdown` / «Исходный», a plain text gets no switch, and an
  HTML-signalled text gets `HTML` / «Исходный»

#### Scenario: Stale format is clamped

- GIVEN an entry with `format: "html"`, no `html_source`, and markdown text
- WHEN the entry is displayed
- THEN the viewer offers `Markdown` / «Исходный» and does not render HTML

#### Scenario: HTML source without stored markup renders its text

- GIVEN an entry with `format: "html"`, no `html_source`, and its text
  detected as `html`
- WHEN the entry is displayed
- THEN the viewer offers `HTML` / «Исходный» and the rendered view sanitizes
  and shows `original_text` instead of reporting an impossible state

#### Scenario: Switching the view never rewrites the source format

- GIVEN any entry whose source format is `markdown` or `html`
- WHEN the user switches between the rendered and verbatim views
- THEN `format` keeps its ingestion value and only `display_mode` changes,
  and the audio, timestamps and normalized text stay untouched

### Requirement: Plain text mode

In `plain` mode the system SHALL show the original text unmodified (markdown
markup such as `**bold**` or `# Header` stays visible), preserving line
breaks. Each line SHALL be wrapped in one `<span data-orig-start
data-orig-end>` run anchor carrying its character offsets in the original
text; when the CSS Custom Highlight API is unavailable, every word SHALL get
its own anchor instead. Word highlighting SHALL work in plain mode on both
paths.

#### Scenario: Markdown source shown verbatim

- GIVEN an entry whose text contains `## Установка` and `**bold**`
- WHEN the viewer is in plain mode
- THEN the markup characters are shown literally and each line's anchor
  carries its original offsets, so words resolve inside it

### Requirement: Markdown mode

In `markdown` mode the system SHALL render the text with `markdown-it`,
including headings, bold/italic, inline code, code blocks with syntax
highlighting, links, lists, and tables. Inline text tokens SHALL be wrapped
in `<span data-orig-start data-orig-end>` run anchors so playback word
highlighting can map timestamps onto the rendered HTML; inline code spans,
locatable fenced code blocks and raw inline HTML SHALL carry anchors as well,
except for mermaid diagrams, indented code blocks, and multi-line fences
nested in a blockquote or list (the word-highlight capability defines the
locator and its exceptions). Tokens containing HTML entities or backslash
escapes SHALL be located through the decoded source skeleton defined by the
word-highlight capability. Without the CSS Custom Highlight API code blocks
render without the highlighter markup, because the fallback needs one anchor
per word.

#### Scenario: Render markdown

- GIVEN an entry with markdown headings, a list, and a code block
- WHEN the viewer is in markdown mode
- THEN the text is rendered as formatted HTML and inline text, inline code
  and code blocks carry `data-orig-*` offsets

### Requirement: HTML mode

In `html` mode the system SHALL render the entry's `html_source` (falling
back to `original_text` when `html_source` is null) as HTML sanitized
through `DOMPurify` before insertion into the DOM. Every word SHALL be
wrapped in a `<span data-orig-start data-orig-end>` element carrying its
codepoint offsets in the extracted text (`original_text`), produced by the
same extraction walker that generated the TTS text — so playback word
highlighting works in HTML mode.

#### Scenario: Sanitized rendering

- GIVEN an entry containing HTML copied from a browser with a `<script>` tag
- WHEN the viewer is in HTML mode
- THEN the HTML is rendered without the script content, sanitized by
  `DOMPurify`

#### Scenario: HTML mode renders stored source with word spans
- GIVEN an HTML-ingested entry with `html_source`
- WHEN the viewer is in HTML mode
- THEN the rendered words carry `data-orig-*` offsets matching the extracted text, and word highlighting follows playback

### Requirement: Mermaid diagram rendering

In `markdown` mode, fenced ` ```mermaid ` code blocks SHALL be rendered as
inline SVG diagrams via `mermaid.js` instead of syntax-highlighted code. The
mermaid theme SHALL follow the current color scheme (`dark` theme in dark
mode, `default` otherwise) and re-render when the scheme changes. If the
diagram source is invalid, the system SHALL keep the raw block visible and
log the error instead of breaking the view. In `plain` mode mermaid blocks
SHALL be shown as source code.

#### Scenario: Render a mermaid block

- GIVEN an entry containing a fenced mermaid block
- WHEN the viewer is in markdown mode
- THEN the block is rendered as an SVG diagram matching the current
  light/dark color scheme

#### Scenario: Invalid mermaid source

- GIVEN an entry with a mermaid block that has a syntax error
- WHEN the viewer renders it
- THEN the raw diagram source stays visible and the rest of the document
  renders normally

### Requirement: Mermaid click-to-zoom

Clicking a rendered mermaid SVG SHALL open a modal dialog titled "Mermaid
diagram" showing the diagram enlarged with horizontal scrolling when needed.

#### Scenario: Zoom a diagram

- GIVEN a rendered mermaid diagram in the viewer
- WHEN the user clicks it
- THEN a modal opens displaying the diagram at a larger size

### Requirement: Select-all inside the viewer

While focus or the selection is inside the viewer, `Ctrl+A` / `Cmd+A` SHALL
select only the rendered text content, not the whole window. When the user
is typing in an input, textarea, or contentEditable element, the default
browser behavior SHALL apply.

#### Scenario: Select rendered text only

- GIVEN the text cursor or selection is inside the viewer content
- WHEN the user presses `Ctrl+A`
- THEN only the viewer's rendered text becomes selected

### Requirement: Read-only rendered content

In every display mode (plain, markdown, HTML) the rendered content SHALL be
inert: clicking a link (`<a>`) inside the viewer SHALL NOT navigate the
webview or trigger any external handler — the click SHALL be intercepted and
its default action prevented. The link's original `href` (verbatim, as in the
source markup) SHALL be visible on hover (tooltip); resolving it against the
webview origin would yield a meaningless localhost URL for relative links.
Interactive elements in rendered content SHALL be inoperable: buttons,
selects, textareas and inputs SHALL be disabled; `<video>`/`<audio>` SHALL
render without media controls; `<details>` SHALL not toggle. Neutralization
SHALL NOT remove the elements from the rendered output and SHALL NOT rely on
sanitization changes that alter the stored `html_source`.

#### Scenario: Click on a link does not navigate

- WHEN the user clicks a link inside the viewer in any display mode
- THEN the webview stays on the application and no navigation or external
  open occurs

#### Scenario: Link URL visible on hover

- GIVEN rendered content containing `<a href="/ru/users/maybe_elf/">`
- WHEN the user hovers the link
- THEN a tooltip shows the original href `/ru/users/maybe_elf/` verbatim

#### Scenario: Form controls are disabled

- GIVEN rendered content containing a `<button>` and a `<select>`
- WHEN the content is displayed
- THEN both controls are disabled and cannot be operated

#### Scenario: Media renders without controls

- GIVEN rendered content containing `<video controls src="...">`
- WHEN the content is displayed
- THEN the video element renders without playback controls

#### Scenario: Mermaid click-to-zoom still works

- WHEN the user clicks a rendered mermaid diagram
- THEN the zoom modal opens (link interception does not affect non-link
  clicks)

### Requirement: Local images in rendered content

In the rendered Markdown and HTML views, when the selected entry has an asset
mode, the viewer SHALL resolve `<img>` elements whose `src` is a relative local
path through `read_local_image(entry_id, url)` and replace the rendered `src`
with the returned `data:` URI. Absolute URLs, protocol-relative URLs, `data:`
and `blob:` sources SHALL be untouched. Resolved URIs SHALL NOT be written to
stored text or history. A failed or missing image SHALL keep its original
`src`; replacing the rendered content or switching entries SHALL restore
authored `src` values.

#### Scenario: Markdown image renders from entry assets

- GIVEN an entry with an asset manifest containing `maps/map_1914.png`
- WHEN the rendered view mounts
- THEN that image's `src` becomes a `data:image/png;base64,` URI and displays

#### Scenario: Remote image is untouched

- GIVEN a rendered image with `src="https://example.com/chart.png"`
- WHEN the viewer resolves local images
- THEN the source remains the original HTTPS URL

#### Scenario: Missing image keeps its authored source

- GIVEN a relative image absent from the manifest
- WHEN the viewer resolves local images
- THEN its `src` remains the authored relative path

### Requirement: Engine-specific labels keep legacy Piper only for old entries
Display helpers SHALL map the legacy `piper` id to its historical label for stored entries, but SHALL NOT list Piper among selectable voices or engines.

#### Scenario: old entry label and current selector
- **GIVEN** an old entry with engine id `piper`
- **WHEN** its parameters are displayed and the engine selector is rendered
- **THEN** the entry shows the legacy Piper label while the selector omits Piper

### Requirement: LaTeX math rendering

In Markdown mode, math spans SHALL be rendered with KaTeX instead of being
shown as raw LaTeX. Inline `\(...\)` and guarded, marker-bearing `$...$` spans
SHALL render as inline KaTeX; `\[...\]` and `$$...$$` spans SHALL render as KaTeX display
math in a block wrapper eligible for horizontal scrolling. A `$...$` span
SHALL be recognized only when the opening dollar is not followed by
whitespace, the closing dollar is not preceded by whitespace, the closing
dollar is not followed by an ASCII digit, and the content carries at least one
of `^`, `=`, `_`, `{` or `}`. A math span SHALL open and close on one line; a
delimiter pair separated by a line break SHALL stay literal text. Code spans
and fenced code blocks SHALL keep their content literal and SHALL NOT produce
math, and an escaped or unmatched delimiter SHALL fall through to the normal
Markdown text path.

#### Scenario: Inline LaTeX formula is rendered

- GIVEN a Markdown entry containing
  `Формула \(n = z^2 \cdot p(1-p) / E^2\) и текст`
- WHEN the viewer is in Markdown mode
- THEN the output contains a KaTeX `.katex` span rather than the raw
  backslash delimiters or `\cdot`, and the formula reads `n=z2⋅p(1−p)/E2`
  in the visible KaTeX HTML

#### Scenario: Display LaTeX formulas are rendered

- GIVEN a Markdown entry containing `$$\frac{a}{b}$$` and a second paragraph
  with `\[x^2 + 1\]`
- WHEN the viewer is in Markdown mode
- THEN both formulas produce KaTeX display markup inside a `.math-display`
  wrapper and are not wrapped in a code block

#### Scenario: Guarded dollar math does not consume prices

- GIVEN a Markdown entry containing `Цена $5 и $10, формула $x^2$`
- WHEN the viewer is in Markdown mode
- THEN `$5 и $10` stays as literal text, while `$x^2$` renders as inline
  KaTeX

#### Scenario: Markerless dollar math stays literal

- GIVEN a Markdown entry containing `$a \cdot b$`
- WHEN the viewer is in Markdown mode
- THEN no `.katex` span is produced and the source stays literal, matching the
  TTS pipeline

#### Scenario: Math does not cross a line break

- GIVEN a Markdown paragraph with `$$`, `a \cdot b` and `$$` on three
  consecutive lines
- WHEN the viewer is in Markdown mode
- THEN no `.katex` span is produced and the delimiters stay literal

#### Scenario: Math inside code stays literal

- GIVEN a Markdown entry with the inline code `` `\(x^2\)` `` and a fenced
  code block containing `$$y$$`
- WHEN the viewer is in Markdown mode
- THEN neither code fragment produces a `.katex` span and both show their
  source text

#### Scenario: Escaped and unmatched delimiters stay text

- GIVEN a Markdown entry containing `\\(x\\)`, `\(x` and `$x`
- WHEN the viewer is in Markdown mode
- THEN no `.katex` span is produced

### Requirement: Math source anchors and fallback

A rendered math span SHALL carry `data-orig-start` and `data-orig-end`
covering its full source span, including delimiters, and
`data-orig-atom="true"` when that source slice can be located. The renderer
SHALL advance its source cursor past the formula so anchors on following text
keep their original codepoint offsets. A formula whose source slice cannot be
located SHALL still render but SHALL NOT carry misleading `data-orig-*`
attributes. When KaTeX rejects a formula, the renderer SHALL show the escaped
literal source including delimiters in a `.math-fallback` wrapper and SHALL
continue rendering the rest of the document.

#### Scenario: Formula anchors preserve surrounding offsets

- GIVEN the Markdown `До \(x^2\)после`
- WHEN the Markdown is rendered
- THEN the formula wrapper covers the source range of `\(x^2\)`, and the
  following text anchor still starts at the `после` position in the original
  text

#### Scenario: Repeated formulas keep distinct source ranges

- GIVEN the Markdown `\(x\) и \(x\)`
- WHEN the Markdown is rendered
- THEN the two `.katex` wrappers have distinct `data-orig-start` ranges and
  neither range overlaps the other

#### Scenario: Unsupported TeX falls back to literal source

- GIVEN the Markdown `До \(\unknowncommand{x}\) после`
- WHEN the Markdown is rendered
- THEN a `.math-fallback` wrapper shows the escaped literal `\unknowncommand`
  source (including delimiters) and the text after it still renders

### Requirement: Markdown math layout

Display math wrappers SHALL constrain their width to the reading pane and
SHALL scroll horizontally when the formula is wider than the pane. Inline
math SHALL stay on the text baseline and wrap with its surrounding paragraph.
Math SHALL inherit the reading pane's text color in light and dark schemes.

#### Scenario: Wide display formula scrolls inside the pane

- GIVEN a display formula wider than the reading column
- WHEN the viewer is in Markdown mode
- THEN the wrapper provides horizontal scrolling without widening the pane

### Requirement: Viewer entry header
The viewer SHALL render an entry header above the scrollable reading area, so
the entry's identity and metadata stay visible while the text scrolls. The
header SHALL contain, from top to bottom:

- a title line with the title and its edit affordances, and a metadata chip
  at its right end;
- a controls row with the note area (the «Добавить заметку» affordance, the
  clamped note, or the note editor) on the left and, at its right end, the
  format display switch when the entry's source format offers rendered views,
  followed by the reading width and scale controls.

The metadata chip SHALL be a button showing the engine of the current
recording (or «не озвучено» when there is no `generation` snapshot) and,
while the entry status is not `ready`, the localized status label in front of
it; the chip SHALL NOT show a status label for a `ready` entry. The chip
SHALL open, on activation, a popover containing the date added and the voice
of the current recording (or «—» when there is no snapshot), labelled
«Добавлено» and «Голос» (EN: "Added", "Voice"). The date SHALL be the
local-time rendering of the naive UTC `created_at` in the app language. The
engine and voice labels speakers by their speaker name, TeraTTS voices by
their stored id, and an unknown id by the stored id.

The title shown SHALL be the stored `title`, or — when it is `null` — the title
derived from `original_text` by the same algorithm the backend uses for
seeding, so legacy entries look identical to freshly added ones. The title line
SHALL be click-to-edit: clicking it or its pencil affordance (visible on hover
or keyboard focus) opens a single-line input seeded with the stored title and
the derived title as placeholder. `Enter` and blur SHALL save, `Esc` SHALL
cancel without persisting, and an empty or whitespace-only value SHALL store
`null` and render the derived fallback again instead of an empty line. Saving
SHALL be optimistic: the new value renders immediately and a rejected IPC call
reverts it and shows the localized red error toast.

The note SHALL render dimmed under the title, in the controls row, clamped to
two lines with an expand/collapse toggle when the text overflows the clamp.
An entry without a note SHALL show the «Добавить заметку» affordance (EN:
"Add a note"). Editing SHALL use an autosize textarea with `Ctrl+Enter`/Save
committing, `Esc`/Cancel discarding, and the same
optimistic-write-with-rollback rule as the title. The note is plain text
with newlines; it SHALL NOT be rendered as Markdown/HTML and SHALL NOT be
sent to TTS.

An incoming `entry_updated` for the displayed entry (for example a status
change or a synthesis completion) SHALL NOT discard an open title or note draft.
The draft is applied or cancelled only by the user's own commit/cancel action.
A successful persisted update SHALL be reflected in the header; when no draft
is open, an externally changed note or title SHALL render the new value.

The format `SegmentedControl` SHALL sit at the right end of the controls row;
it SHALL NOT be rendered for a plain source that offers no rendered view. The
reading-typography controls (#354/#357) SHALL follow it in the same right-end
group and SHALL stay available in every display mode, including a plain source.

#### Scenario: Legacy entry renders the derived title

- **GIVEN** an entry with `title: null` and `original_text` starting with `## Установка`
- **WHEN** the viewer renders the header
- **THEN** the title line shows `Установка` and no explicit title is stored

#### Scenario: Title editing is keyboard-complete

- **GIVEN** an entry displayed in the viewer
- **WHEN** the user opens the title editor, types a value and presses `Enter`
- **THEN** `set_entry_title` persists the trimmed value, the header shows it
  immediately, and pressing `Esc` instead leaves the stored title untouched

#### Scenario: Blur commits the title

- **GIVEN** an entry displayed in the viewer
- **WHEN** the user types a value in the title editor and moves focus away
  without pressing `Enter`
- **THEN** `set_entry_title` persists the trimmed value and the header shows it
  immediately

#### Scenario: Clearing the title returns to the derived fallback

- **GIVEN** an entry with a stored title
- **WHEN** the user opens the editor, clears the input and saves
- **THEN** `null` is persisted and the header shows the derived title

#### Scenario: Note editing and clearing

- **GIVEN** an entry without a note
- **WHEN** the user clicks «Добавить заметку», types text and presses `Ctrl+Enter`
- **THEN** `set_entry_note` persists the trimmed note and the header shows the
  clamped note; clearing the textarea and saving removes it and restores the
  «Добавить заметку» state

#### Scenario: A long note clamps and expands

- **GIVEN** an entry whose note is longer than two lines
- **WHEN** the header renders
- **THEN** the note is clamped to two lines with an expand toggle
- **AND** activating the toggle shows the full note and collapses it back

#### Scenario: Draft survives an entry update

- **GIVEN** the note editor is open with an unsaved draft
- **WHEN** an `entry_updated` event changes the entry's status
- **THEN** the draft text and the open editor are preserved

#### Scenario: Failed save rolls back with a toast

- **GIVEN** an entry whose title is `"Старое"`
- **WHEN** the user saves a new title and the IPC call rejects
- **THEN** the header shows `"Старое"` again and a red localized error toast is
  shown

#### Scenario: Metadata chip for an entry without audio

- **GIVEN** a ready entry whose `generation` is `null`
- **WHEN** the header renders and the user activates the metadata chip
- **THEN** the chip shows «не озвучено» and no status label, and the popover
  shows the local date added and «—»

#### Scenario: Metadata chip for a recorded entry

- **GIVEN** a ready entry whose `generation` records engine `silero_native` and
  voice `xenia`
- **WHEN** the header renders and the user activates the metadata chip
- **THEN** the chip shows `Silero (нативный)` and no «Готово», and the popover
  shows the local date added and `Xenia`

#### Scenario: Non-ready status shows in the metadata chip

- **GIVEN** a `processing` entry
- **WHEN** the header renders
- **THEN** the metadata chip shows «Обработка» before the engine label and
  contains no «Готово»

#### Scenario: Note and viewer controls share the controls row

- **GIVEN** an entry with a note and a Markdown source
- **WHEN** the header renders
- **THEN** the note and the viewer controls are in the same header row, with
  the controls at its right end

#### Scenario: Reading controls stay available in a plain source

- **GIVEN** a plain-text entry with no display switch
- **WHEN** the viewer renders
- **THEN** the reading width and scale controls are present in the header's
  controls row and the format switch is absent

