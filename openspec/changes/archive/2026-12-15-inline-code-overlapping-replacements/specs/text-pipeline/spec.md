## ADDED Requirements

### Requirement: Inline code spans supersede earlier replacements

An inline-code span SHALL be read as code even when an earlier phase committed
a replacement inside it — a single quote folded by the quote phase for an
engine without that glyph, a compatibility glyph already narrated, or a
collapsed space. The span's reading SHALL supersede those interior
replacements and cover the span's whole original range in the character
mapping; the backticks SHALL NOT survive into the engine input. For GigaEdge,
which folds `'` to `"`, `` `'static` `` SHALL read «статик» without backticks.

#### Scenario: Inline code with a folded apostrophe

- GIVEN the input "Заголовок `Sheet::title` принимает `'static` и `impl IntoElement + 'static`"
- WHEN the pipeline processes it with the GigaEdge profile
- THEN the output contains no backtick, the quoted span reads as code, and
  every character belongs to the GigaEdge alphabet
