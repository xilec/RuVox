## ADDED Requirements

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
