## MODIFIED Requirements

### Requirement: Prose references and structural leftovers

A surviving `#` in prose SHALL be read before it reaches an engine: a hash
immediately followed by an ASCII digit in the source is an issue or pull-request
reference and SHALL read «номер» before the number (`#360` → «номер 360»),
while any other hash SHALL read «решётка» from the shared `SYMBOLS` table. The
digit test MUST run on the source text, because the number phases have already
spoken the digits by the time the leftover-symbol phase runs.

A structural character that survived every phase SHALL be dropped as a word
boundary — `_`, `[`, `]`, `{`, `}`, `$` and `\` behave like the unpaired `_`
already described: a space takes its place when it sat between two
non-whitespace neighbours, and no space is added when a boundary already
exists. `%` MUST NOT be dropped: a native profile reads a percentage with it. A
backslash is a leftover only outside a drive-prefixed path: the path phase
consumes that token whole and reads it with «бэкслэш» separators, so the two
rules cannot fight.

An HTML entity SHALL be decoded before the content phases, because it encodes
one character and the entity itself is not speech. The decoder runs as a
tracked replacement, and the tracker refuses to rewrite a replaced region, so
the character a numeric entity encodes SHALL be mapped to speech inside the
decoder: `&amp;` reads «амперсанд», `&lt;` and `&gt;` «меньше» and «больше»,
`&nbsp;` a space, `&mdash;` the dash the dash phase would have produced, an
ASCII letter its letter name, a digit its digit word, a quote-like entity the
quote mark, and anything else a space. An unknown entity SHALL be dropped
whole. A literal `&` that survived every phase SHALL read «амперсанд» from the
shared table, so an encoded and a literal ampersand read the same. A symbol
inside an inline-code span SHALL read from that table as well, because the
code-word chain passes an unrecognized symbol through unchanged: `` `&` ``
reads «амперсанд» and `` `|` `` reads «пайп».

A `@` that survived every earlier phase (a mention `@tianyicui`, a bare `@` or
an at sign between words) SHALL be read as «собака», surrounded by spaces, on
every profile, using the shared `SYMBOLS` table entry. Email addresses and URL
components SHALL keep their existing reading: the email phase consumes their
`@` before the leftover-symbol phase runs.

Invariant: the text handed to an alphabet-gated engine SHALL NOT contain `#`,
`[`, `]`, `{`, `}`, `$`, `&`, `@` or `\` outside a native code-block span, so
a Markdown construct the passes do not recognize still cannot block the
preview with the "Символ вне алфавита движка" card.

#### Scenario: Issue reference reads as a number

- GIVEN the input "Смотри #360 и #441"
- WHEN the pipeline processes it
- THEN the output reads "Смотри номер триста шестьдесят и номер четыреста
  сорок один" and contains no hash

#### Scenario: Other hash reads as a symbol

- GIVEN the input "цвет #fff и C#"
- WHEN the pipeline processes it
- THEN each hash reads «решётка» and no `#` reaches the engine

#### Scenario: Unpaired bracket is a word boundary

- GIVEN the input "массив [1, 2] и конец"
- WHEN the pipeline processes it
- THEN the output contains no bracket and the words stay apart

#### Scenario: Percentage and path keep their character

- GIVEN the input "рост 50% и C:\\tmp\\file.txt"
- WHEN the pipeline processes it with a native profile
- THEN the output keeps `%`, and the drive-prefixed path is read whole instead
  of leaving backslashes

#### Scenario: Encoded ampersand reads like a literal one

- GIVEN the inputs "A &amp; B" and "A & B"
- WHEN the pipeline processes them with the GigaEdge profile
- THEN both read "эй амперсанд би" and neither contains `&`

#### Scenario: Numeric entity decodes to speech

- GIVEN the inputs "дефис&#8212;тут", "цифра &#49;" and "&#x41;"
- WHEN the pipeline processes them
- THEN they read "дефис-тут", "цифра один" and "эй"

#### Scenario: Unknown entity is dropped

- GIVEN the input "&foo; текст"
- WHEN the pipeline processes it with the GigaEdge profile
- THEN the output reads "текст" and contains neither `&` nor the entity name

#### Scenario: Stray backslash is a word boundary

- GIVEN the input "слэш \q и конец"
- WHEN the pipeline processes it with the GigaEdge profile
- THEN the output reads "слэш кью и конец" and contains no backslash

#### Scenario: Drive-prefixed path is read whole

- GIVEN the input "путь C:\\tmp\\app.yml"
- WHEN the pipeline processes it with the GigaEdge profile
- THEN the output reads "путь си двоеточие бэкслэш темп бэкслэш апп точка имл"

#### Scenario: Symbol inside inline code is named

- GIVEN the inputs "символ `&` в коде" and "запусти `ls | grep`"
- WHEN the pipeline processes them with the GigaEdge profile
- THEN they read "символ амперсанд в коде" and "запусти лс пайп греп", and
  neither contains a bare symbol

#### Scenario: Mention in prose reads as a word

- GIVEN the input "Improved composer statistics by @tianyicui"
- WHEN the pipeline processes it with the GigaEdge profile
- THEN the output reads «импровед композер статистикс би собака тианиикуи»
  and contains no `@`

#### Scenario: A lone at sign between words is spoken

- GIVEN the input "связь @user и foo@bar"
- WHEN the pipeline processes it with the Silero Native profile
- THEN the output reads «связь собака юзер и фу собака бар» and contains no
  `@`

#### Scenario: Email address keeps its reading

- GIVEN the input "Пишите на user@example.com."
- WHEN the pipeline processes it with the GigaEdge profile
- THEN the output reads «Пишите на юзер собака экзампл точка ком.» and
  contains no `@`

#### Scenario: TeraTTS profile also reads the sign

- GIVEN the input "by @tianyicui"
- WHEN the pipeline processes it with the TeraTTS profile
- THEN the output reads «by собака tianyicui» and contains no `@`
