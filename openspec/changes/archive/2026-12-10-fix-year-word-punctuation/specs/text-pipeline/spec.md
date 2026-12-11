## MODIFIED Requirements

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

Punctuation or Markdown markup glued to the year word SHALL NOT change the
reading: the word SHALL be recognized as if that punctuation were absent, and the
punctuation SHALL stay in the output ("2026 год," → "две тысячи двадцать шестой
год,"). The same rule SHALL hold for a written date's year word ("15 января 2026
года." → "пятнадцатое января две тысячи двадцать шестого года") and for the
year-range word ("2020–2024 годы." → "с две тысячи двадцатого по две тысячи
двадцать четвёртый год.").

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
- THEN the year reads as an ordinal and the markup survives: "(две тысячи
  двадцать четвёртый год)" and "**две тысячи двадцать четвёртый год**"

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
