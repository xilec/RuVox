## ADDED Requirements

### Requirement: A fenced code block is delimited by its own fence line

The code-block phase SHALL find a fenced block as a line that starts with three
or more backticks or tildes and a line of at least as many of the same
character that carries nothing but whitespace after the run. A run of the other
fence character, or of the same character shorter than the opening run, SHALL
be content of the block.

#### Scenario: A drawing with a tilde separator stays one block

- GIVEN a ``` block whose content contains a line ` . - ~~~ - .`
- WHEN the pipeline processes it under the reference profile
- THEN the whole block is replaced by its reading and no `|` from the drawing
  reaches the text

#### Scenario: An unclosed fence runs to the end

- GIVEN the input ends with an opening ``` fence and no closing fence
- WHEN the pipeline processes it
- THEN the remaining text is the block's content

#### Scenario: A fence glued to a word is not a block

- GIVEN the input `код:```python`
- WHEN the pipeline processes it
- THEN the three backticks are not treated as a fence

### Requirement: The text after a block keeps its own line break

The reading of a block SHALL replace the block's lines without consuming the
newline that follows the closing fence.

#### Scenario: Words after a block do not glue to its reading

- GIVEN `Смотри:\n```python\nprint('hi')\n```\nКонец.`
- WHEN the pipeline processes it
- THEN the text after the reading starts on a new line
