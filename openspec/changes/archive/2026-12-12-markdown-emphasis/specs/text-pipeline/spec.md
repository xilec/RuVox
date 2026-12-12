## MODIFIED Requirements

### Requirement: Markdown constructs

The system SHALL normalize Markdown structure before content phases: inline
code spans (`` `code` ``) SHALL be processed as code (snake_case, kebab-case,
or camelCase normalization applied to the span content, with Greek letters
and arrows pre-expanded), and an English word in inline code SHALL read
exactly as the same word reads in prose — the span SHALL NOT use the
per-letter transliteration table. When the span content is a filesystem path
(starts with `/`, `~`, `./` or `../` and contains `/`), it SHALL instead be
read by the path normalizer, the same one a path in prose goes through. ATX
headings (`#` through `######`) SHALL be stripped while the heading text is
kept; links `[text](url)` SHALL be reduced to their link text, with the URL
removed and the text left available for later normalization phases; numbered
list markers `N.` at line start SHALL be replaced with the Russian ordinal
followed by a colon ("первое:", "второе:", …, "десятое:" for 1–10, and the
cardinal number words for larger numbers).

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

#### Scenario: Heading stripped

- GIVEN the input "## Установка"
- WHEN the pipeline processes it
- THEN the output is "Установка" with no hash characters

#### Scenario: Link reduced to text

- GIVEN the input "См. [документацию](https://example.com/docs)"
- WHEN the pipeline processes it
- THEN the output contains "документацию" and does not contain the URL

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

#### Scenario: Emphasis delimiters stripped

- GIVEN the input "**жирный** текст и _курсив_"
- WHEN the pipeline processes it
- THEN the output is "жирный текст и курсив" and contains neither `*` nor `_`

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


### Requirement: Years, ordinals, and decades

A four-digit value in the year band 1000–2199 SHALL read as a masculine
ordinal when the text makes it a year: a following year word ("год", "года",
"году", "годом", "годе", "годы", "годов", "годах"), a preceding month
name in the nominative or
a season/period word ("лето", "весна", "осень", "зима", "начало", "конец",
"середина", "весной"), or a `с/со/от … по/до` frame. The year word SHALL
select the case: "год" and "годы" nominative, "года" and "годов" genitive,
"году" dative after "к"/"ко"/"по" and prepositional otherwise, "годом"
instrumental, "годе" and "годах" prepositional. A year that is not made a year
by context SHALL stay a cardinal number. A year followed by the abbreviation
"г." SHALL read as a genitive ordinal plus "года". Years 1900–1999 SHALL drop
the leading "одна" and keep "тысяча" ("1900" → "тысяча девятисотый", "1999" →
"тысяча девятьсот девяносто девятый"); "2000" SHALL read as one word
("двухтысячный").

Punctuation glued to the year word SHALL NOT change the
reading: the word SHALL be recognized as if that punctuation were absent, and the
punctuation SHALL stay in the output ("2026 год," → "две тысячи двадцать шестой
год,"). The same rule SHALL hold for a written date's year word ("15 января 2026
года." → "пятнадцатое января две тысячи двадцать шестого года") and for the
year-range word ("2020–2024 годы." → "с две тысячи двадцатого по две тысячи
двадцать четвёртый год.").

Markdown emphasis around the year word SHALL be stripped by the Markdown phase
before the year is recognized, so a bolded year reads without its markers
("**2024 год**" → "две тысячи двадцать четвёртый год"). The rule that markup
next to the word is read as if it were absent still holds; what changed is that
the delimiters no longer survive into the output.

An ordinal suffix — a hyphen plus a case ending from "-й", "-я", "-е", "-ю",
"-го", "-му", "-м", "-ми", "-х", "-ых", "-ые", "-ым", "-ом", "-ем", "-им",
"-ой", "-ый", "-ое", "-ая", "-ую", "-его", "-ому", "-ыми" — SHALL select
the gender, number and case of the ordinal ("5-й этаж" → "пятый этаж", "2-я
попытка" → "вторая попытка", "21-го числа" → "двадцать первого числа", "к
1-му мая" → "к первому мая", "перед 3-м этажом" → "перед третьим этажом", "в
3-ю очередь" → "в третью очередь", "1-ми" → "первыми"). A bare "-й" SHALL be
resolved from the head noun: the feminine form with the preposition's case
before a feminine head ("из 5-й главы" → "из пятой главы"), otherwise the
masculine nominative ("5-й этаж" → "пятый этаж"). A bare "-х" SHALL read the
cardinal genitive by default ("из 2-х частей" → "из двух частей", "в 2-х
шагах" → "в двух шагах") and the ordinal plural only before a class-like head
("в 5-х классах" → "в пятых классах"). A plain number after a rank or class
head noun ("глава", "часть", "том", "раздел", "квартал", "этаж") SHALL read as
an ordinal and agree with the head's form ("глава 2" → "глава вторая", "том 2"
→ "том второй", "часть 3" → "часть третья").

Round years ending in zero in 1900–2099, and round two-digit values 20–90,
SHALL read as decade words when the suffix is "-х"/"-ых" or "-е"/"-ые" ("в
1990-х" → "в девяностых", "1990-е годы" → "девяностые годы", "в 2000-х" → "в
двухтысячных", "в 1910-х годах" → "в десятых годах", "в 2010-х годах" →
"в две тысячи десятых годах", "в 90-е" → "в девяностые"). A two-digit decade
SHALL read as a decade only when the next word is a year word or absent ("в
30-х годах" → "в
тридцатых годах"); otherwise the suffix SHALL read as an ordinal ("20-е
место" → "двадцатое место"). An uppercase Roman numeral from II to XXXIX
before "век", "веке", "века" or "веков" SHALL read as an ordinal in that
word's case ("в XX веке" → "в двадцатом веке"), and the Arabic suffix form
SHALL agree the same way ("в 20-м веке" → "в двадцатом веке").

#### Scenario: Year word selects the case

- GIVEN the inputs "в 2024 году", "с 1999 года" and "к 2030 году"
- WHEN the pipeline processes them with the reference profile
- THEN the years read as ordinals in the required case: "в две тысячи двадцать
  четвёртом году", "с тысяча девятьсот девяносто девятого года" and "к две
  тысячи тридцатому году"

#### Scenario: Year after a month or season

- GIVEN the inputs "лето 2024" and "в начале 2024 года"
- WHEN the pipeline processes them with the reference profile
- THEN the year reads genitive plus "года": "лето две тысячи двадцать
  четвёртого года" and "в начале две тысячи двадцать четвёртого года"

#### Scenario: Year abbreviation

- GIVEN the input "Выпуск 2024 г."
- WHEN the pipeline processes it with the reference profile
- THEN the year reads "две тысячи двадцать четвёртого года"

#### Scenario: 1900 and 2000 do not carry одна

- GIVEN the inputs "в 1900 году" and "2000 год"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "в тысяча девятисотом году" and "двухтысячный год"

#### Scenario: Ordinal suffix selects gender, number and case

- GIVEN the inputs "5-й этаж", "2-я попытка", "1-е место", "21-го числа", "к
  1-му мая", "перед 3-м этажом", "в 3-ю очередь" and "1-ми"
- WHEN the pipeline processes them with the reference profile
- THEN the suffixes select the forms: "пятый этаж", "вторая попытка", "первое
  место", "двадцать первого числа", "к первому мая", "перед третьим этажом",
  "в третью очередь" and "первыми"

#### Scenario: Bare -й resolves by the head noun

- GIVEN the inputs "5-й этаж", "из 5-й главы" and "в 5-й главе"
- WHEN the pipeline processes them with the reference profile
- THEN the first is masculine nominative and the other two are feminine in the
  preposition's case: "пятый этаж", "из пятой главы" and "в пятой главе"

#### Scenario: Bare -х resolves by the head noun

- GIVEN the inputs "из 2-х частей", "в 2-х шагах" and "в 5-х классах"
- WHEN the pipeline processes them with the reference profile
- THEN the default is the cardinal genitive and a class-like head takes the
  ordinal plural: "из двух частей", "в двух шагах" and "в пятых классах"

#### Scenario: Rank head noun reads a plain number as an ordinal

- GIVEN the inputs "глава 2", "том 2" and "часть 3"
- WHEN the pipeline processes them with the reference profile
- THEN the number reads as an ordinal agreeing with the head: "глава вторая",
  "том второй" and "часть третья"

#### Scenario: Decades

- GIVEN the inputs "в 1990-х годах", "1990-е годы", "в 90-е" and "в 30-х
  годах"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "в девяностых годах", "девяностые годы", "в девяностые"
  and "в тридцатых годах"

#### Scenario: Non-year head keeps the ordinal

- GIVEN the input "20-е место"
- WHEN the pipeline processes it with the reference profile
- THEN it reads as the ordinal "двадцатое место", not as a decade

#### Scenario: Centuries

- GIVEN the inputs "в XX веке" and "в 20-м веке"
- WHEN the pipeline processes them with the reference profile
- THEN both read as "в двадцатом веке"

#### Scenario: Sentence punctuation after the year word

- GIVEN the inputs "2026 год,", "в 2024 году." and "к 2030 году,"
- WHEN the pipeline processes them with the reference profile
- THEN the years read as ordinals in the required case: "две тысячи двадцать
  шестой год,", "в две тысячи двадцать четвёртом году." and "к две тысячи
  тридцатому году,"

#### Scenario: Markup around the year word

- GIVEN the inputs "(2024 год)" and "**2024 год**"
- WHEN the pipeline processes them with the reference profile
- THEN the year reads as an ordinal: "(две тысячи двадцать четвёртый год)" and
  "две тысячи двадцать четвёртый год" — the bracket stays, the emphasis
  delimiters are structure and are stripped

#### Scenario: Year word after a written date is read once

- GIVEN the input "1 января 2024 года."
- WHEN the pipeline processes it with the reference profile
- THEN the date reads "первое января две тысячи двадцать четвёртого года." with
  the year word consumed once, not "года года"

#### Scenario: Year-range word keeps the range reading

- GIVEN the inputs "2020–2024 годы." and "с 2020 по 2024 год."
- WHEN the pipeline processes them with the reference profile
- THEN both read "с две тысячи двадцатого по две тысячи двадцать четвёртый
  год.", with the sentence period kept

#### Scenario: Mixed paragraph with a glued year word

- GIVEN the paragraph "Четвёртый абзац проверяет цифры и знаки: 2026 год, 44,1
  килогерца, 100 процентов. Цифры должны читаться так же, как в обычном
  ответе."
- WHEN the pipeline processes it with the reference profile
- THEN the year reads as an ordinal and the neighbouring values keep their
  readings: "…: две тысячи двадцать шестой год, сорок четыре целых одна
  десятая килогерца, сто процентов. …"


### Requirement: Operators and special symbols (Piper retired)
The system SHALL replace the multi-character operators `===`, `!==`, `->`,
`=>`, `>=`, `<=`, `!=`, `==`, `&&`, `||` with their spoken forms ("===" →
"строго равно", "->" → "стрелка"), processing them longest-first via
`TRACKED_OPERATOR_KEYS`; a single `=` MUST NOT be replaced at this phase, so the
longest-first operator pass is not disturbed — the leftover-symbol phase reads
the remaining one later.

The system SHALL replace Greek letters (`GREEK_LETTERS`), math symbols
(`MATH_SYMBOLS`), and arrow symbols (`ARROW_SYMBOLS`) with their Russian names,
surrounded by spaces. A tilde directly before a number SHALL be read as "около"
("~46" → "около 46").

The same phase SHALL read a bare `<` and `>` that survived the operator phase
as "меньше" and "больше", also surrounded by spaces, so a comparison, a shell
redirect or a pasted markup tag is spoken instead of reaching the engine. The
readings come from the shared `SYMBOLS` table (the same one the inline-code and
identifier normalizers use), so a single table entry owns the wording.
Multi-character operators take priority: they are consumed by the operator
phase that runs first, so only the remaining single brackets are read here.

The same phase SHALL read a `+` that survived every earlier phase as "плюс",
also surrounded by spaces, one reading per sign, so a run `++` reads "плюс
плюс". A `+` SHALL NOT be read when it is the explicit stress mark of a
dictionary reading: the token the mark sits in, with its marks removed, is a
word of some entry's spoken form that carries a mark (`М+осква`). That is a
pronunciation hint the engine consumes rather than text, and its position
already carries no sound of its own. The shape alone MUST NOT decide it — an
expression such as `а+а` looks exactly like a mark — so the exception is
resolved against the dictionary, not against the surrounding letters. A `+`
that an earlier phase already narrated never reaches this phase — the
identifier table spells `C++` as "си плюс плюс" and a numeric sign makes `+7`
read "плюс семь".

The same phase SHALL read a bare `/` that survived every earlier phase as
"слэш", surrounded by spaces, one reading per sign, so a run `//` reads "слэш
слэш". URLs, absolute paths, inline code and operators are narrated by their
own phases before this one, so what reaches the leftover phase is a slash no
rule owns: a branch name (`feat/quality-metrics-ui`), a relative path
(`ai/rules/conventions.md`) or a ratio. The pipeline MUST NOT try to tell a
branch name from a file path — both read the same way, which is the whole point
of the rule.

The same phase SHALL read a bare `=` that survived every earlier phase as
"равно", surrounded by spaces, one reading per sign. A formula such as
`a = b` is narrated «а равно б» instead of losing the sign; `==`, `===`, `>=`,
`<=`, `!=`, `+=` and the rest are consumed by the longest-first operator pass
and never reach this phase.

The same phase SHALL narrate a `*` that survived emphasis pairing. A run that
stands unspaced between two word characters with a digit on one side keeps its
multiplication reading from the shared `SYMBOLS` table (`2*3` → "умножить",
`x**2` → "степень"); any other surviving star is a wildcard or a fragment of
broken markup and SHALL be dropped as a word boundary, with a space when it sat
between two non-whitespace characters. An `_` that survived every phase (a
dunder the emphasis pass did not pair, a key, an aligned snippet) SHALL be
dropped the same way: no engine alphabet carries it, and dropping it without a
space would glue its neighbours. Leaving either character to the engine is not
an option — the Russian models drop it silently and glue the neighbours, and an
alphabet-gated model reports it unreadable and blocks the preview (issue #441).

Invariant: the text handed to an engine SHALL NOT contain a stray `<`, `>`,
`+`, `/`, `=` or `*`, nor any `_`, outside a native code-block span (those
spans are restored after every narrating phase, and the TeraTTS adapter
neutralises their tag delimiters before wrapping), and SHALL NOT contain a `+`
other than a dictionary stress mark. TeraTTS reads a `+` as the stress marker
its frontend writes before a stressed vowel, and it strips every `+` from the source words
when it aligns timestamps, so a stray one both misleads the model and breaks
the word-count alignment. A stray `/` is worse than a lost character: the
Russian engines drop it without a pause and glue the two neighbours into one
word (`фит/квалити` → «фитквалити»).

#### Scenario: Strict equality operator

- GIVEN the input "a === b"
- WHEN the pipeline processes it
- THEN the operator is read as "строго равно" and not as three separate
  equals signs

#### Scenario: Greek letters

- GIVEN the input "α = β"
- WHEN the pipeline processes it
- THEN the letters are read as "альфа" and "бета", and the single "=" is not
  consumed by the operator phase but read as "равно" by the leftover-symbol
  phase, giving «альфа равно бета»

#### Scenario: Tilde as approximately

- GIVEN the input "~46 секунд"
- WHEN the pipeline processes it
- THEN the tilde is read as "около" before the number

#### Scenario: Comparison operator keeps its two-character reading

- GIVEN the input "если a >= b"
- WHEN the pipeline processes it
- THEN the pair is read as "больше или равно" and never as a separate
  "больше" plus "равно"

#### Scenario: Pasted markup tag is narrated

- GIVEN the input "Тег <div> тут"
- WHEN the pipeline processes it with any engine profile
- THEN the output contains neither `<` nor `>`: the opening bracket reads
  "меньше" in front of the tag name and the closing one reads "больше"

#### Scenario: Native code block keeps its tag delimiters

- GIVEN a fenced code block routed `Native` whose content is `Vec<T>`
- WHEN the pipeline processes it
- THEN the bracket narration does not touch the restored code text, and only
  the adapter neutralises the delimiters before wrapping

#### Scenario: A standalone plus is spoken

- GIVEN the input "`resEdit` + `applyEdit` прогоняются по хэшам"
- WHEN the pipeline processes it with the `teratts` profile
- THEN the output contains no `+` and the operator reads "плюс", so no stray
  stress mark reaches the engine

#### Scenario: A plus inside a word is spoken too

- GIVEN the input "если a+b больше"
- WHEN the pipeline processes it
- THEN the plus reads as a spoken operator ("если эй плюс би больше") instead
  of staying as punctuation

#### Scenario: A dictionary stress mark survives

- GIVEN a dictionary entry "moskva" → "М+осква" and the input "в moskva сегодня"
- WHEN the pipeline processes it under an engine profile that renders the mark
- THEN the output reads "в М+осква сегодня": the mark of a dictionary reading is
  kept instead of being spoken as "плюс"

#### Scenario: A mark-shaped plus without a dictionary entry is spoken

- GIVEN no dictionary entry for the token, and the input "зам+ок и а+а"
- WHEN the pipeline processes it
- THEN both pluses are punctuation and read aloud ("зам плюс ок и а плюс а"): a
  plus is a mark only when the dictionary says so

#### Scenario: A run of pluses reads once per sign

- GIVEN the input "счёт ++ в конце"
- WHEN the pipeline processes it
- THEN the output reads "счёт плюс плюс в конце"

#### Scenario: A branch name slash is spoken

- GIVEN the input "Ветка feat/quality-metrics-ui готова"
- WHEN the pipeline processes it with the `silero_native` profile
- THEN the slash reads "слэш" and the output contains no `/`:
  «Ветка фит слэш квалити метрикс ю ай готова»

#### Scenario: A relative path is spoken the same way

- GIVEN the input "правки в ai/rules/conventions.md"
- WHEN the pipeline processes it with the `silero_native` profile
- THEN both slashes read "слэш" and the file name reads by its dictionary
  entries, keeping the pinned extension dot: «правки в эй ай слэш рулс слэш
  конвеншнс.эм ди»

#### Scenario: A slash run reads once per sign

- GIVEN the input "путь a//b"
- WHEN the pipeline processes it
- THEN the run reads "слэш слэш": «путь эй слэш слэш би»

#### Scenario: A lone equals is spoken

- GIVEN the input "scrollWidth = clientWidth"
- WHEN the pipeline processes it with the `silero_native` profile
- THEN the sign reads "равно" and the output contains no `=`

#### Scenario: A multi-character operator is not double-read

- GIVEN the input "a >= b"
- WHEN the pipeline processes it
- THEN the pair reads "больше или равно" exactly once; the leftover-symbol
  phase finds no `=` left to speak

#### Scenario: A star in a formula keeps its multiplication reading

- GIVEN the input "2*3"
- WHEN the pipeline processes it with the reference profile
- THEN the sign reads "умножить": «два умножить три»

#### Scenario: An unpaired star is not read as a symbol

- GIVEN the input "**kwargs"
- WHEN the pipeline processes it with the reference profile
- THEN the unpaired markers are dropped and the identifier reads "кваргс"
  without a "степень" in front of it

#### Scenario: A surviving underscore separates words

- GIVEN the input "имя_файла"
- WHEN the pipeline processes it
- THEN the underscore reads as a word boundary, never as a character: «имя
  файла»

