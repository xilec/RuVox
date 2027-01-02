# Delta: text-pipeline

## MODIFIED Requirements

### Requirement: Dates and times

The numeric span layer SHALL read calendar values as "<день-ordinal> <месяц в
родительном падеже> <год-ordinal> года": ISO dates (`YYYY-MM-DD`), European
dotted dates (`DD.MM.YYYY`), dotted ISO (`YYYY.MM.DD`), slashed dates in both
orders, written dates ("31 декабря 2024"), and dates without a year ("5
марта"). The day SHALL be a neuter ordinal; the year SHALL be a masculine
genitive ordinal. The day SHALL read nominative when the date is a label, the
genitive after "от", "до", "с", "со", "из", "около" and "после", the
dative after "к" and "ко", the prepositional after "о", "об" and "при", and
the accusative after "по".
An optional "года"/"год"/"г." after a written date's year SHALL be
consumed with it. A two-digit year SHALL read as 20YY, and a day-first
European order SHALL be assumed when the date is ambiguous.

A dotted `DD.MM.YY` triple is ambiguous with a dotted semantic version and
SHALL be read as a calendar date only when a date marker is present in the
surrounding clause and no strong version marker is present; a date noun still
beats the weak version noun "обновление". A date marker is a form of "дата"
or "число", a year word ("год", "года", "году", "годом", "годе",
"годы", "годов", "годах", "г.", "гг") or a date preposition ("от",
"до", "с", "со", "по", "на", "в", "во", "за", "из", "около",
"после", "при", "о", "об", "к", "ко", "между") or its English
counterpart ("date", "on", "since", "until", "before", "after"). A
version marker is a form of
"версия", "ядро", "Linux"/"линукс", "kernel", "билд"/"build",
"сборка", "пакет", "прошивка", "драйвер", "модуль", a form of the English
"version", "package", "firmware", "driver", "module", a version label
("LTS", "rc", "beta", "alpha", "stable", "preview", "canary") or a
form of "обновление"/"update".
The markers are looked for within four words on either side of the triple,
inside the same sentence and clause (a comma or semicolon ends the window). A
version noun SHALL prevent the date reading even when a date preposition is
present ("обновление до 7.3.11" reads as a version); a date noun SHALL beat
the weak version noun "обновление" ("Дата обновления: 15.01.24" reads as a
date); opposing noun-level markers SHALL fall back to the dotted version
reading, and so SHALL a triple with no markers ("7.3.11" → "семь точка три
точка одиннадцать"). A dotted triple with a four-digit year group
(`DD.MM.YYYY`, `YYYY.MM.DD`) SHALL stay a calendar date without markers.

A date SHALL claim the whole dotted token: a dotted triple immediately
followed by another dot group ("7.3.11.2", "7.3.11.rc1"), a pre-release
suffix ("7.3.11-rc1") or another alphanumeric continuation
("15.01.2024abc") SHALL NOT be read as a date, and its dotted groups SHALL
go through the version reading. A glued Russian year word
("31.12.2024г.", "15.01.24года") SHALL be consumed with the date and SHALL
NOT count as such a continuation.

A four-digit year in 1900–2100 followed by a hyphen and a one- or
two-digit month
("2024-12") SHALL read as a year-month — "<month in the nominative> <year
genitive ordinal> года" — and MUST NOT be read as a numeric range.

A dotted date-like value with an out-of-range day, month or year SHALL NOT be
read as a calendar date; its dotted groups fall to the version reading
("32.13.2024" → "тридцать два точка тринадцать точка две тысячи двадцать
четыре").

The layer SHALL read clock times `HH:MM` and `HH:MM:SS` with two-digit minutes
as number words plus "час/часа/часов", "минута/минуты/минут" and
"секунда/секунды/секунд"; zero minutes and seconds SHALL be omitted ("12:00" →
"двенадцать часов"). A time that is one bound of a `с … до …` range SHALL take
the genitive, and a left bound with zero minutes and seconds SHALL drop the
hour noun ("с 10:00 до 18:00" → "с десяти до восемнадцати часов"). A time with
an out-of-range component SHALL NOT be a time and SHALL fall through to the
number reading ("25:00" → "двадцать пять:ноль"). Date and time values SHALL be
claimed by the numeric span phase in the same scan, so they cannot race the
other numeric shapes, and the layer SHALL leave every word around the span
untouched, including a capital letter.

A date or time construct whose context is English (the Numbers rule) SHALL be
read in English on the narrated route: a date reads "the <day ordinal> of
<Month>, <year register>" ("12.05.2024" → "the twelfth of May, twenty
twenty-four"), a year-month reads "<Month> <year register>" ("2024-12" →
"December twenty twenty-four"), and a clock time reads "<hour> <minutes>" with
"oh" before a one-digit minute and the hour alone at zero minutes ("09:30" →
"nine thirty", "09:05" → "nine oh five"), with non-zero seconds appended as "and
<n> seconds". The readings SHALL be transliterated into Cyrillic on the narrated
route.

In English context a date or time construct SHALL be spelled as Latin English
words on the native route: a date reads "the <day ordinal> of <Month>, <year
register>" ("12.05.2024" → "the twelfth of May, twenty twenty-four"), a
year-month reads "<Month> <year register>" ("2024-12" → "December twenty
twenty-four"), and a clock time reads "<hour> <minutes>" with "oh" before a
one-digit minute and the hour alone at zero minutes ("09:30" → "nine thirty",
"09:05" → "nine oh five"), with non-zero seconds appended as "and <n> seconds".
The replacement SHALL be covered by one prose-Latin span.

#### Scenario: ISO date

- GIVEN the input "Релиз 2024-12-31"
- WHEN the pipeline processes it with the reference profile
- THEN the date is read as "тридцать первое декабря две тысячи двадцать
  четвёртого года"

#### Scenario: European dotted date

- GIVEN the input "Дата: 15.01.2024"
- WHEN the pipeline processes it with the reference profile
- THEN the date is read as "пятнадцатое января две тысячи двадцать четвёртого
  года"

#### Scenario: Date after a preposition takes the required case

- GIVEN the inputs "Отчёт от 15.01.2024" and "До 31.12.2024 осталось два дня"
- WHEN the pipeline processes them with the reference profile
- THEN the days read in the genitive: "Отчёт от пятнадцатого января две тысячи
  двадцать четвёртого года" and "До тридцать первого декабря две тысячи
  двадцать четвёртого года осталось два дня"

#### Scenario: Date pair after с … по … keeps the capital

- GIVEN the input "С 01.01.2024 по 31.12.2024"
- WHEN the pipeline processes it with the reference profile
- THEN the left date reads in the genitive and the right date in the
  accusative: "С первого января две тысячи двадцать четвёртого года по
  тридцать первое декабря две тысячи двадцать четвёртого года", and the
  capital "С" before the span is untouched

#### Scenario: Written date

- GIVEN the inputs "31 декабря 2024" and "5 марта"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "тридцать первое декабря две тысячи двадцать четвёртого
  года" and "пятое марта"

#### Scenario: Two-digit year is the 2000s

- GIVEN the input "Дата: 15.01.24"
- WHEN the pipeline processes it with the reference profile
- THEN the two-digit year reads as 2024 and the date reads "пятнадцатое января
  две тысячи двадцать четвёртого года"

#### Scenario: Version marker prevents the date reading

- GIVEN the input "Версия ядра Linux 7.3.11"
- WHEN the pipeline processes it with the reference profile
- THEN the version reads "семь точка три точка одиннадцать" and no Russian
  month or year ordinal appears

#### Scenario: Bare ambiguous dotted triple reads neutrally

- GIVEN the input "7.3.11"
- WHEN the pipeline processes it with the reference profile
- THEN it reads "семь точка три точка одиннадцать" and not a calendar date

#### Scenario: Conflicting markers fall back to the neutral reading

- GIVEN the input "Дата выхода ядра Linux 7.3.11"
- WHEN the pipeline processes it with the reference profile
- THEN the version reads "семь точка три точка одиннадцать" and no Russian
  month or year ordinal appears

#### Scenario: A longer dotted version is not a date

- GIVEN the inputs "7.3.11.2" and "7.3.11-rc1"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "семь точка три точка одиннадцать точка два" and "семь
  точка три точка одиннадцать эр си один"

#### Scenario: A glued year word stays with the date

- GIVEN the input "Приказ от 31.12.2024г."
- WHEN the pipeline processes it with the reference profile
- THEN the year word is consumed and the date reads "Приказ от тридцать
  первого декабря две тысячи двадцать четвёртого года"

#### Scenario: Year-month is not a range

- GIVEN the input "2024-12"
- WHEN the pipeline processes it with the reference profile
- THEN it reads as "декабрь две тысячи двадцать четвёртого года" and not as a
  range with two bounds

#### Scenario: Clock time omits zero minutes and seconds

- GIVEN the inputs "10:30" and "08:00:00"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "десять часов тридцать минут" and "восемь часов"

#### Scenario: Time range drops the left hour noun

- GIVEN the input "с 10:00 до 18:00"
- WHEN the pipeline processes it with the reference profile
- THEN it reads as "с десяти до восемнадцати часов"

#### Scenario: Invalid time falls through to numbers

- GIVEN the input "В 25:00 встреча"
- WHEN the pipeline processes it with the reference profile
- THEN the time is not recognized and the digits are read by the number rules
  as "В двадцать пять:ноль встреча"

#### Scenario: English-context date reads the English form

- GIVEN the Silero profile and the input "the release landed on 12.05.2024"
- WHEN the pipeline processes it
- THEN the date reads "зэ твелфс ов мэй, твенти твенти-фо" and no Russian month
  or ordinal appears

#### Scenario: English-context date is spelled on the native route

- GIVEN the TeraTTS profile and the input "the release landed on 12.05.2024"
- WHEN the pipeline processes it
- THEN the output reads "the release landed on the twelfth of May, twenty
  twenty-four" and one prose-Latin span covers the date
