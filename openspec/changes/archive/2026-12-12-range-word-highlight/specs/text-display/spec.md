# Delta: text-display

## MODIFIED Requirements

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
