## ADDED Requirements

### Requirement: LaTeX math delimiters and commands

In addition to the `$$…$$` and marker-bearing `$…$` math delimiters, the
pipeline SHALL treat a matched inline LaTeX pair `\(...\)` and a matched
display pair `\[...\]` on one line as math delimiters. This pass SHALL run
before the Markdown escape pass, because that pass otherwise consumes `\(` and
`\)` as escaped literal parentheses. Both delimiter runs SHALL be removed while
the inner formula stays available to the later phases; when the opening
delimiter follows a non-whitespace character and the formula starts with a
non-whitespace character, one space SHALL take its place so the formula does
not glue to the preceding word. A delimiter whose backslash is itself escaped
by an odd preceding backslash run SHALL be treated as ordinary Markdown escape
text, not as a math span. An unmatched delimiter SHALL fall through to the
normal Markdown escape handling.

Inside a recognized math span (`$$…$$`, marker-bearing `$…$`, `\(...\)`,
`\[...\]`), a LaTeX math command from the shared command table SHALL read as
the spoken form of its canonical Unicode symbol: `\cdot` and `\times` →
«умножить», `\approx` → «приблизительно равно», `\neq` and `\ne` → «не равно»,
`\le` and `\leq` → «меньше или равно», `\ge` and `\geq` → «больше или равно»,
`\pm` → «плюс минус», `\div` → «разделить», `\sqrt` → «корень», `\infty` →
«бесконечность», `\sum` → «сумма», `\prod` → «произведение», `\to` and
`\rightarrow` → «стрелка», `\leftarrow` → «стрелка влево», `\leftrightarrow`
→ «двунаправленная стрелка», `\Rightarrow` → «следует», `\Leftarrow` →
«следует из», `\Leftrightarrow` → «эквивалентно». The reading SHALL be padded
so it cannot glue to neighbouring text. A command outside a recognized math
span, and a command absent from the table, SHALL keep the existing fallback;
the pipeline is not a general LaTeX parser.

#### Scenario: Inline LaTeX formula is spoken

- **GIVEN** the input `Формула \(a \cdot b \approx c\)`
- **WHEN** the pipeline processes it with the GigaEdge profile
- **THEN** the output reads `Формула эй умножить би приблизительно равно си` and
  contains no backslash, `cdot`, `approx` or caret

#### Scenario: Display LaTeX formula is spoken

- **GIVEN** the input `Формула \[x^2 + 1\]`
- **WHEN** the pipeline processes it with the GigaEdge profile
- **THEN** the output reads `Формула икс в степени два плюс один` and contains
  no bracket or backslash

#### Scenario: Unmatched escaped parenthesis stays literal

- **GIVEN** the input `Скобка \( и текст`
- **WHEN** the pipeline processes it with the GigaEdge profile
- **THEN** the output contains `( ` and no backslash

### Requirement: Caret exponent in prose

A `^` that survives every earlier phase SHALL be read in prose as «в степени»,
surrounded by spaces, once per sign, so `x^2` reads «икс в степени два» after
the numeric phase has spoken the digit. The reading SHALL apply on every
profile and to formula content whose delimiters were removed. Inside a native
code-block span the caret SHALL remain untouched (the span is restored after
the narrating phases), and inline code SHALL keep the shared symbol table's
«каретка» reading. Invariant: the text handed to an alphabet-gated engine SHALL
NOT contain `^` outside a native code-block span.

#### Scenario: Caret reads as a power

- **GIVEN** the input `Формула $x^2 + y^2$`
- **WHEN** the pipeline processes it with the GigaEdge profile
- **THEN** the output reads `Формула икс в степени два плюс вай в степени два`
  and contains no `^`

#### Scenario: Reported formula leaves no caret

- **GIVEN** the input `\(n = z^2 \cdot p(1-p) / E^2\)`
- **WHEN** the pipeline processes it with the GigaEdge profile
- **THEN** the output contains `зет в степени два` and `и в степени два`, reads
  `умножить`, and contains no `^`, `\`, `cdot` or Latin letter
