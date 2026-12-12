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

#### Scenario: Version and hash in inline code

- GIVEN the inputs "`v0.7.0`" and "`f34168f`"
- WHEN the pipeline processes them
- THEN they read "в ноль точка семь точка ноль" and "ф три четыре один шесть
  восемь ф", and the output contains no ASCII digit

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
