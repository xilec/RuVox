## ADDED Requirements

### Requirement: Rendered math is one highlight atom

The word index SHALL treat an anchor carrying `data-orig-atom="true"` as one
segment regardless of its visible text length. It SHALL ignore text nodes
inside `.katex-mathml` so hidden MathML is not indexed as narrated text. A
timestamp range overlapping a math atom SHALL paint the whole formula's
visible KaTeX HTML, and the class fallback SHALL paint the atom's wrapper
element. The index SHALL continue to treat a non-atom anchor with a text
length equal to its source range as a run and split it into words.

#### Scenario: Formula anchor is one segment

- GIVEN a `data-orig-atom="true"` anchor over the range 5-20 whose visible
  text has several words
- WHEN the word index is built
- THEN it contains one segment for 5-20 and a timestamp range inside the
  formula resolves to that whole wrapper

#### Scenario: Hidden MathML is not indexed

- GIVEN a KaTeX formula with a MathML block and visible `.katex-html` text
- WHEN the word index is built
- THEN it does not contain text nodes from `.katex-mathml`, and the painted
  range targets the visible KaTeX HTML

#### Scenario: Class fallback paints the formula wrapper

- GIVEN an engine without the CSS Custom Highlight API and a math atom
- WHEN a timestamp overlaps the formula
- THEN the atom's wrapper element receives the `word-highlight` class and
  the class is removed again when playback clears
