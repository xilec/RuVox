## ADDED Requirements

### Requirement: Chunk termination

The engine SHALL terminate every paragraph chunk before the acoustic stage.
When the chunk text, ignoring trailing whitespace and closing quotes or
brackets, does not end with `.`, `!` or `?`, the engine SHALL append `.` to the
text it passes to the stresser and the model. The appended mark SHALL NOT
change the source ranges of the words or the pause after the chunk: a piece
cut at a comma or a space keeps the chunker's clause or word pause. A chunk that already ends with a
sentence-final mark SHALL be unchanged by the termination step.

#### Scenario: A chunk cut at a semicolon

- GIVEN a paragraph chunk whose last non-space character is `;`
- WHEN the chunk reaches the acoustic stage
- THEN the text ends with `.`
- AND the word source ranges are unchanged

#### Scenario: A terminated chunk is untouched

- GIVEN a paragraph chunk ending with `.`, `!` or `?`
- WHEN the chunk reaches the acoustic stage
- THEN no mark is appended

#### Scenario: A closing quote after the mark

- GIVEN a paragraph chunk ending with a sentence mark followed by a closing
  quote or bracket
- WHEN the chunk reaches the acoustic stage
- THEN no mark is appended

#### Scenario: A cut chunk keeps the chunker's pause

- GIVEN a chunk cut mid-sentence at a comma or a space
- WHEN the chunk is terminated
- THEN the pause after the chunk is the chunker's clause or word pause, not
  the sentence pause

#### Scenario: A closing quote without a mark

- GIVEN a paragraph chunk ending with a closing quote or bracket and no
  sentence mark
- WHEN the chunk reaches the acoustic stage
- THEN a `.` is appended after the closing quote or bracket
- AND the word source ranges are unchanged
