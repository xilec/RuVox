# Delta: html-ingestion

## MODIFIED Requirements

### Requirement: Text extraction with word spans

The system SHALL extract TTS text from the sanitized DOM with a single
walker implementation shared by ingestion and rendering. The walker SHALL:

- exclude the subtrees of `nav`, `footer`, `aside`, `script`, `style`,
  `head`, `noscript`, `template`, `svg`, `math`, `button`, `select`,
  `option`, `optgroup`, and `datalist`;
- separate block-level elements from surrounding text with newlines and
  emit a newline for `<br>` / `<hr>`;
- collapse inline whitespace (treating NBSP as a regular space) and trim
  the result;
- assign every word a codepoint offset range in the extracted text,
  exposed to the viewer as `data-orig-*` anchors (one anchor per word in
  HTML mode, because whitespace collapsing makes a rendered node's text
  length differ from its source slice).

The extracted text SHALL become the entry's `original_text`, so the TTS
pipeline, char-mapping, and word timestamps all refer to it unchanged.

#### Scenario: Paragraphs and code
- GIVEN sanitized HTML `<p>Вызови <code>getUserData()</code> через <b>API</b></p>`
- WHEN extraction runs
- THEN the extracted text is `Вызови getUserData() через API` and the word `API` carries offsets `[27, 30)` in that text

#### Scenario: Chrome elements excluded
- GIVEN sanitized HTML with a `<nav>` menu, a `<button>`, and a `<p>` paragraph
- WHEN extraction runs
- THEN the extracted text contains only the paragraph content

#### Scenario: Block structure becomes newlines
- GIVEN sanitized HTML with two consecutive `<p>` elements
- WHEN extraction runs
- THEN the two paragraphs appear on separate lines in the extracted text
