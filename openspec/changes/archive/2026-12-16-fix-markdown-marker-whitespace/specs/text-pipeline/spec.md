## ADDED Requirements

### Requirement: Markdown markers survive collapsed whitespace

A Markdown numbered-list marker SHALL be recognized with optional leading
horizontal indentation (spaces or tabs), including nested items, and regardless
of how many spaces follow `N.`. Its replacement SHALL be the Russian ordinal
followed by a colon, with no unmatched ordinal sentence such as «один.».

A structural marker whose matched span includes whitespace SHALL still be
removed or replaced when the whitespace phase already collapsed that
whitespace into a committed replacement: ATX headings, blockquotes, `*`, `+`
and Unicode bullet markers, task-list checkboxes, footnote definitions and
references, template markers, and numbered-list markers. The marker replacement
SHALL absorb the interior whitespace replacement and cover the marker's whole
original range in the character mapping; no marker characters or leading
padding SHALL remain in the output.

A marker match that overlaps a committed replacement whose current text is not
whitespace SHALL be skipped instead of absorbed, so an escaped literal at line
start (`\#`, `\+`, `1\.`) stays literal and is not treated as structure.

#### Scenario: Indented numbered-list markers with doubled spaces

- GIVEN the input "    1.  Трансляция адресов\n    2.  Защита\n\n1.  Драйвер\n2.  Устройство"
- WHEN the pipeline processes it with the GigaEdge profile
- THEN the output is "первое:Трансляция адресов\nвторое:Защита\n\nпервое:Драйвер\nвторое:Устройство"

#### Scenario: Doubled spaces do not keep other structural markers

- GIVEN the input "##   Заголовок\n\n*   пункт\n+   ещё\n\n>   цитата\n\n- [ ]   задача\n\nШаблон {{   name   }}"
- WHEN the pipeline processes it with the GigaEdge profile
- THEN the output is "Заголовок\n\nпункт\nещё\n\nцитата\n\nзадача\n\nШаблон нейм"


#### Scenario: Escaped markers stay literal

- GIVEN the input "\# Заголовок\n\+ пункт\n1\. Пункт"
- WHEN the pipeline processes it with the GigaEdge profile
- THEN the output is "решётка Заголовок\nплюс пункт\nодин. Пункт"
