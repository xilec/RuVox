## ADDED Requirements

### Requirement: Markdown tables

The system SHALL recognize a Markdown table block by its delimiter row
(`|---|:---:|`, with or without outer pipes) and SHALL NOT narrate the
delimiter row. Each remaining row SHALL be rewritten as one sentence: the first
cell is the row label followed by a full stop, the other cells follow as one
semicolon-separated group, and the row ends with a full stop. A trailing
colon, comma or semicolon on the label SHALL be dropped before the full stop is
added.

The rewrite SHALL touch only structural characters — the delimiter row, the
pipes, the spaces around them and the line's leading and trailing whitespace —
so cell text still passes through the later numeric, English and dictionary
phases exactly as the same text in prose. A line that contains a pipe but is
not followed by a delimiter row SHALL be left unchanged.

#### Scenario: Table row reads as label and values

- GIVEN the Markdown input "| Движок | Качество |\n|---|---|\n| GigaEdge | 83 | 73 |"
- WHEN the pipeline processes it with a profile that expands digits
- THEN the delimiter row is gone and the output is
  "Движок. Качество.\nGigaEdge. восемьдесят три; семьдесят три."

#### Scenario: Alignment colons in the delimiter row

- GIVEN the Markdown input "| A | B |\n|:---|---:|\n| 1 | 2 |"
- WHEN the pipeline processes it
- THEN the output is "A. B.\n1. 2." and the delimiter row is not spoken

#### Scenario: Cell text still goes through content phases

- GIVEN the Markdown input "| Piper | 58 |\n|---|---|"
- WHEN the pipeline processes it with a profile that narrates Latin and
  expands digits
- THEN the output is "пайпер. пятьдесят восемь." — the cell text is read as
  prose, not left native

#### Scenario: A pipe in prose is not a table

- GIVEN the input "a | b\nc | d" with no delimiter row
- WHEN the pipeline processes it
- THEN the output is unchanged

#### Scenario: Empty cells do not produce empty sentences

- GIVEN the Markdown input "| A | | C |\n|---|---|---|\n| 1 | | 2 |"
- WHEN the pipeline processes it
- THEN the output is "A. C.\n1. 2." with no doubled separators

#### Scenario: Label punctuation before the full stop

- GIVEN the Markdown input "| Метрика: | 5 |\n|---|---|"
- WHEN the pipeline processes it with a profile that expands digits
- THEN the output is "Метрика. пять." with no colon before the stop
