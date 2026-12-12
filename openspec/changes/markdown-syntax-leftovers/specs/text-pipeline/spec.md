## MODIFIED Requirements

### Requirement: Markdown constructs

The system SHALL normalize Markdown structure before content phases: inline
code spans (`` `code` ``) SHALL be processed as code (snake_case, kebab-case,
or camelCase normalization applied to the span content, with Greek letters
and arrows pre-expanded), and an English word in inline code SHALL read
exactly as the same word reads in prose — the span SHALL NOT use the
per-letter transliteration table. Digits inside an identifier or a code span
SHALL be read as numbers, and a dot between two digits SHALL read as «точка» —
no engine alphabet carries a digit, so `` `v0.7.0` `` reads «в ноль точка семь
точка ноль» and `` `f34168f` `` reads «ф три четыре один шесть восемь ф»; other
punctuation inside such a token SHALL carry no sound, and a table reading SHALL
outrank the split (`mp3` keeps «эм пэ три»). When the span content is a
filesystem path (starts with `/`, `~`, `./` or `../` and contains `/`), it SHALL
instead be read by the path normalizer, the same one a path in prose goes
through. ATX headings (`#` through `######`) SHALL be stripped while the
heading text is kept; links `[text](url)` SHALL be reduced to their link text,
with the URL removed and the text left available for later normalization
phases; numbered list markers `N.` at line start SHALL be replaced with the
Russian ordinal followed by a colon ("первое:", "второе:", …, "десятое:" for
1–10, and the cardinal number words for larger numbers).

Emphasis delimiters SHALL be stripped before any content phase, the same way
headings and links are: a matched pair of `*` or `_` runs SHALL be removed, and
a space SHALL take the place of a removed run when the character next to it in
the source is a word character — `слово**склейка**слово` reads as three words,
while `**жирный**` at a word boundary loses its markers alone. Pairing follows
CommonMark's delimiter flanking, so an intraword underscore never opens
emphasis and `get_user_data` stays one identifier; nested pairs
(`**a *b* c**`) are stripped innermost first; a pair MUST NOT span a blank
line, and MAY cross a line break only when neither run could also play the
other role, so a stray `**kwargs` opener on one line cannot capture the opener
of a real pair on the next. A run that pairs with nothing SHALL be left for the
leftover-symbol phase. A `*` or `+` bullet marker at line start SHALL be
stripped as structure as well; a leading `-` SHALL NOT be, because it is also
the dialogue dash and the dash phase owns its reading.

A separator dropped between two spaces SHALL leave a single space — removing a
marker from `a ** b` otherwise leaves the two source spaces adjacent and the
line reads with a double gap. A merged closer that CommonMark would split
(`**жирный *курсив***`) is not split: it closes the inner pair and the outer
opener is left to the leftover-symbol phase, which drops it as broken markup,
so the line still reads without markers.

The same structural pass SHALL read the rest of the syntax a pasted document
carries, each as structure rather than speech, and SHALL keep the inner text
editable by the later phases (a construct is unwrapped in separate passes, not
replaced as a whole, because `TrackedText` skips an already-replaced region and
a link text or an image alt text would never reach the identifier or the
English phase):

- A backslash escape (`\*`, `\_`) SHALL lose the backslash and keep the
  character; the unescape runs before the emphasis scan, so an escaped
  delimiter is never paired as markup.
- An image `![alt](url)` SHALL keep its alt text and lose the address.
- A reference link `[text][label]` and a collapsed link `[text][]` SHALL keep
  their text; a link reference definition line (`[label]: url`) SHALL be
  dropped whole.
- A task-list checkbox (`- [ ]`, `- [x]`) SHALL be removed together with its
  bullet.
- A footnote reference (`[^1]`) SHALL be dropped; a footnote definition SHALL
  keep its text and lose its label.
- A `~~~` fence SHALL read as a code block exactly like a ``` fence.
- A setext heading underline (a line of `=` or `-` under its text) and a
  thematic-break line SHALL be dropped; the heading text above the underline
  stays.
- An autolink (`<https://…>`, `<user@example.com>`) SHALL keep its address and
  lose the angle brackets, so the URL phase reads the address.
- A struck-out run `~~text~~` SHALL read as its text; a lone `~` (an
  approximation sign) has no closing pair and is left alone.
- Template markers (`{{ … }}`, `{% … %}`) SHALL be removed and the content
  between them read as prose.
- Math delimiters SHALL be removed: `$$…$$` always, and `$…$` only when the
  span carries a math marker (`^`, `=`, `_`, a brace), so a price keeps the
  currency reading the numeric phase gives it.

#### Scenario: Heading stripped

- GIVEN the input "## Установка"
- WHEN the pipeline processes it
- THEN the output is "Установка" with no hash characters

#### Scenario: Setext heading stripped

- GIVEN the input "Заголовок\n========="
- WHEN the pipeline processes it
- THEN the output is "Заголовок" and contains neither `=` nor a repeated
  «строго равно»

#### Scenario: Link reduced to text

- GIVEN the input "См. [документацию](https://example.com/docs)"
- WHEN the pipeline processes it
- THEN the output contains "документацию" and does not contain the URL

#### Scenario: Reference link keeps its text

- GIVEN the input "Текст [ссылка][1]\n\n[1]: https://example.com"
- WHEN the pipeline processes it
- THEN the output contains "ссылка", neither `[` nor `]`, and no URL

#### Scenario: Numbered list marker

- GIVEN the input "1. Первый пункт"
- WHEN the pipeline processes it
- THEN the marker (including its trailing space) is replaced so the line
  reads "первое:Первый пункт"

#### Scenario: Inline code normalized as identifier

- GIVEN the input "Вызови `get_user` здесь"
- WHEN the pipeline processes it
- THEN the inline code span is read as "гет юзер"

#### Scenario: Inline code word reads like prose

- GIVEN the input "Смотри `view` и `--force`"
- WHEN the pipeline processes it
- THEN the words read "вью" and "форс" — the same as outside backticks — not
  the letter-by-letter "виев" and "форке"

#### Scenario: Inline code path reads as a path

- GIVEN the input "Проверь `~/.dsh/cordis.patch.yml`"
- WHEN the pipeline processes it
- THEN the span reads "тильда слэш точка дш слэш кордис точка патч точка имл"
  instead of a character-by-character transliteration the engine would skip

#### Scenario: Version and hash in inline code

- GIVEN the inputs "`v0.7.0`" and "`f34168f`"
- WHEN the pipeline processes them
- THEN they read "в ноль точка семь точка ноль" and "ф три четыре один шесть
  восемь ф", and the output contains no ASCII digit

#### Scenario: Emphasis delimiters stripped

- GIVEN the input "**жирный** текст и _курсив_"
- WHEN the pipeline processes it
- THEN the output is "жирный текст и курсив" and contains neither `*` nor `_`

#### Scenario: Strikethrough stripped

- GIVEN the input "~~зачёркнутый~~ текст"
- WHEN the pipeline processes it
- THEN the output is "зачёркнутый текст" with no tilde

#### Scenario: Emphasis around a numbered item

- GIVEN the input "**1. Первый пункт**"
- WHEN the pipeline processes it with the reference profile
- THEN the emphasis is stripped first and the line reads "первое:Первый пункт"

#### Scenario: Intraword underscore stays an identifier

- GIVEN the input "get_user_data"
- WHEN the pipeline processes it with the reference profile
- THEN the underscores are not emphasis and the identifier reads "гет юзер
  дата"

#### Scenario: Bullet marker stripped

- GIVEN the input "* пункт списка"
- WHEN the pipeline processes it
- THEN the bullet is structure and the line reads "пункт списка"

#### Scenario: Task-list checkbox dropped

- GIVEN the input "- [ ] задача\n- [x] сделано"
- WHEN the pipeline processes it
- THEN the output reads "задача\nсделано" and contains no bracket

#### Scenario: Footnote keeps its text

- GIVEN the input "Текст[^1]\n\n[^1]: сноска"
- WHEN the pipeline processes it
- THEN the output reads "Текст\n\nсноска" and contains no bracket

#### Scenario: Escaped star is a literal

- GIVEN the input r"Звёздочка \* не курсив"
- WHEN the pipeline processes it
- THEN the backslash is gone and the star is not read as emphasis

#### Scenario: Tilde fence is a code block

- GIVEN the input "~~~rust\nfn main() {}\n~~~"
- WHEN the pipeline processes it with the GigaEdge profile
- THEN the block takes the code path and no brace reaches the engine

#### Scenario: Autolink keeps its address

- GIVEN the input "См. <https://example.com>"
- WHEN the pipeline processes it
- THEN the output reads the address and contains neither `<` nor `>`

#### Scenario: Template markers dropped

- GIVEN the input "Шаблон {{ name }} и {% if %}"
- WHEN the pipeline processes it
- THEN the output reads "Шаблон нейм и иф" with no brace

## ADDED Requirements

### Requirement: Prose references and structural leftovers

A surviving `#` in prose SHALL be read before it reaches an engine: a hash
immediately followed by an ASCII digit in the source is an issue or pull-request
reference and SHALL read «номер» before the number (`#360` → «номер 360»),
while any other hash SHALL read «решётка» from the shared `SYMBOLS` table. The
digit test MUST run on the source text, because the number phases have already
spoken the digits by the time the leftover-symbol phase runs.

A structural character that survived every phase SHALL be dropped as a word
boundary — `_`, `[`, `]`, `{`, `}` and `$` behave like the unpaired `_` already
described: a space takes its place when it sat between two non-whitespace
neighbours, and no space is added when a boundary already exists. `%` and `\`
MUST NOT be dropped: a native profile reads a percentage and a Windows path
with them.

Invariant: the text handed to an alphabet-gated engine SHALL NOT contain `#`,
`[`, `]`, `{`, `}` or `$` outside a native code-block span, so a Markdown
construct the passes do not recognize still cannot block the preview with the
"Символ вне алфавита движка" card.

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

- GIVEN the input "рост 50% и путь C:\\tmp"
- WHEN the pipeline processes it with a native profile
- THEN the output keeps `%` and `\`
