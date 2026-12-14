## MODIFIED Requirements

### Requirement: Ranges and percentages

The numeric span layer SHALL read numeric ranges `N–M` with a hyphen, an en
dash or an em dash, with or without surrounding spaces, as "от <N> до <M>"
with both bounds in the genitive. Bounds that are plain integers and both fall
in 1000–2199 SHALL use the ordinal genitive ("от двухтысячного до две
тысячи двадцать четвёртого"). A year range followed by "годы", "гг.", "год",
"годах" or "годов" SHALL read "с <ordinal genitive> по <ordinal accusative>
год" ("1812–1814 годы" → "с тысяча восемьсот двенадцатого по тысяча
восемьсот четырнадцатый год"). A range whose bounds are plain integers and
whose right bound is the left bound plus one, with nothing attached after it,
SHALL keep the hyphenated pair reading with both bounds as cardinals ("2-3
раза" → "два-три раза"). A range may share one trailing unit, percentage,
currency or scale word; it SHALL be read in the plural genitive ("от пяти до
десяти килограммов", "от десяти до двадцати процентов", "от десяти до
четырнадцати тысяч"), and a fixed unit SHALL keep its own form. A fractional
bound SHALL read as a fractional numeral ("от полутора до двух").

The layer SHALL read percentages `N%` with or without a space as number words
plus the correctly declined "процент/процента/процентов". A decimal
percentage SHALL keep "точка" between the integer and fractional digits and
read "процентов". A percentage range `N–M%` SHALL read as one unit "от … до …
процентов" with both bounds in the genitive and the fixed genitive plural. A
number after a genitive trigger — "от", "до", "с", "со", "из", "около",
"более", "менее", "свыше", "после", "для", "без", "у", "порядка", "младше",
"старше" — SHALL read in the genitive, so "от 5 до 10", "с 5 до 10" and "более
5 %" read their bounds in the genitive.

The layer SHALL read approximation prefixes and suffixes together with the
construct that follows them: "~" → "около" plus the genitive ("около пяти"),
"≈" → "примерно" ("примерно пять"), "±" → "плюс-минус" ("плюс-минус пять"),
and a trailing "+" → "и больше" ("пять и больше"). The prefix SHALL be
consumed together with a range as well: "~" and "≈" read "примерно от <X> до
<Y>", "±" reads "плюс-минус от <X> до <Y>", and both bounds stay in the
genitive ("~10–14 тыс." → "примерно от десяти до четырнадцати тысяч"). The
prefix SHALL be consumed together with a number whose digits are glued to a
Latin letter run, read as the number in the prefix's case followed by the
letters' names ("~3B" → "около трёх би", "≈3B" → "примерно три би", "~30k" →
"около тридцати кей"). A Latin letter run glued to a number without an
approximation prefix SHALL stay with the abbreviation layer ("46k" → "сорок
шесть кей").

A range or percentage construct whose context is English (the Numbers rule) SHALL
be read in English on the narrated route: a range reads "<left> to <right>"
("10-20" → "ten to twenty"), a range whose bounds are calendar years reads both
bounds in the year register ("2020–2024" → "twenty twenty to twenty
twenty-four"), a percentage reads the cardinal plus the invariant "percent"
("50%" → "fifty percent", "1%" → "one percent"), and a shared trailing unit,
percentage or currency attaches to the right bound ("10–20%" → "ten to twenty
percent"). The English reading carries no genitive agreement: a genitive trigger
in an English sentence does not change the wording.

In English context a range or percentage construct SHALL be spelled as Latin
English words on the native route: a range reads "<left> to <right>" ("10-20" →
"ten to twenty"), a range whose bounds are calendar years reads both bounds in
the year register ("2020–2024" → "twenty twenty to twenty twenty-four"), a
percentage reads the cardinal plus the invariant "percent" ("50%" → "fifty
percent"), and a shared trailing unit, percentage or currency attaches to the
right bound ("10–20%" → "ten to twenty percent"). The replacement SHALL be
covered by one prose-Latin span.

#### Scenario: Simple range

- GIVEN the input "10-20"
- WHEN the pipeline processes it with the reference profile
- THEN the range is read as "от десяти до двадцати"

#### Scenario: En-dash range with a unit

- GIVEN the input "5–10 кг"
- WHEN the pipeline processes it with the reference profile
- THEN the range reads "от пяти до десяти килограммов" and both bounds are in
  the genitive

#### Scenario: Percentage range

- GIVEN the input "Рост на 10-20% за квартал"
- WHEN the pipeline processes it with the reference profile
- THEN the range is read as "от десяти до двадцати процентов" and no bare
  "-" or "%" remains in the output

#### Scenario: Percentage agreement

- GIVEN the inputs "1 %", "2 %", "22 %" and "0 %"
- WHEN the pipeline processes them with the reference profile
- THEN the noun agrees with the count: "один процент", "два процента",
  "двадцать два процента" and "ноль процентов"

#### Scenario: Decimal percentage

- GIVEN the input "99.9%"
- WHEN the pipeline processes it with the reference profile
- THEN the percentage is read as "девяносто девять точка девять процентов"

#### Scenario: Year range reads ordinal bounds

- GIVEN the input "2020–2024"
- WHEN the pipeline processes it with the reference profile
- THEN both bounds are ordinals in the genitive: "от две тысячи двадцатого до
  две тысячи двадцать четвёртого"

#### Scenario: Year range followed by a year word reads с … по …

- GIVEN the input "2020–2024 годы"
- WHEN the pipeline processes it with the reference profile
- THEN it reads as "с две тысячи двадцатого по две тысячи двадцать четвёртый
  год" and no bare dash remains

#### Scenario: Adjacent counts keep the hyphen

- GIVEN the inputs "2-3 раза" and "5–6 страниц"
- WHEN the pipeline processes them with the reference profile
- THEN they read as hyphenated pairs: "два-три раза" and "пять-шесть страниц"

#### Scenario: Decimal range bound

- GIVEN the input "1,5–2 кг"
- WHEN the pipeline processes it with the reference profile
- THEN the range reads "от полутора до двух килограммов"

#### Scenario: Approximated number

- GIVEN the inputs "~5 минут", "≈ 5 минут", "±5" and "5+"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "около пяти минут", "примерно пять минут", "плюс-минус
  пять" and "пять и больше"

#### Scenario: Approximated range

- GIVEN the inputs "~10–14 тыс. токенов" and "~30–35k токенов"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "примерно от десяти до четырнадцати тысяч токенов" and
  "примерно от тридцати до тридцати пяти кей токенов", and no "~" remains in
  the output

#### Scenario: Approximated number with a letter run

- GIVEN the inputs "~3B", "~30k" and "≈3B"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "около трёх би", "около тридцати кей" and "примерно три
  би", and no approximation symbol or raw digit remains in the output

#### Scenario: A letter run without a prefix stays with the abbreviation layer

- GIVEN the inputs "46k" and "Qwen4-35B-A3B"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "сорок шесть кей" and "квен четыре-тридцать пять би-эй три
  би"

#### Scenario: Range shares a scale word

- GIVEN the input "10–14 тыс."
- WHEN the pipeline processes it with the reference profile
- THEN the range reads "от десяти до четырнадцати тысяч"

#### Scenario: Genitive trigger makes the bound genitive

- GIVEN the inputs "от 5 до 10", "с 5 до 10" and "более 5 %"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "от пяти до десяти", "с пяти до десяти" and "более пяти
  процентов"

#### Scenario: English-context range and percentage

- GIVEN the Silero profile and the input "growth of 10-20%"
- WHEN the pipeline processes it
- THEN the range reads "тен ту твенти пёрсэнт" and neither bound is a Russian
  numeral

#### Scenario: English-context range is spelled on the native route

- GIVEN the TeraTTS profile and the input "growth of 10-20%"
- WHEN the pipeline processes it
- THEN the output reads "growth of ten to twenty percent" and one prose-Latin
  span covers the range
