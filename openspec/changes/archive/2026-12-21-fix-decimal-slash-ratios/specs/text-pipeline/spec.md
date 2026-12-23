## MODIFIED Requirements

### Requirement: Numbers

The numeric span layer SHALL read standalone integers as Russian cardinal
number words with gender agreement from the head noun that follows ("42 книги"
→ "сорок две книги", "1 рубль" → "один рубль") and with the genitive case
after a genitive trigger ("от 5" → "от пяти"). A lone scale word SHALL drop
the leading "одна"/"один": "1000" → "тысяча", "1 500" → "тысяча пятьсот",
"1 000 000" → "миллион", while "2 000" → "две тысячи" keeps the numeral. A
space- or NBSP-separated group of exactly three digits SHALL be part of the
same number, not a second number ("10 000" → "десять тысяч", "1 234,56" → "одна
тысяча двести тридцать четыре целых пятьдесят шесть сотых").

A standalone integer that the layer reads as a cardinal SHALL be read in English
instead when its context is English: the nearest word on each side SHALL be
English prose, or English prose on one side and a sentence edge on the other
(start or end of the text, a paragraph break, terminal punctuation), and the
sentence SHALL contain no Cyrillic word. Whitespace, punctuation and other
digits SHALL be transparent while the neighbour is found, so a comma does not
end the sentence. A Russian word on either side SHALL keep the Russian reading;
a Latin identifier, a URL, an inline code fragment or a user-dictionary token
SHALL NOT count as English prose. The English reading SHALL use the cardinal
register with no "and" between hundreds and tens, and a value above 999 999 999
SHALL read digit by digit.

The English reading SHALL be rendered by the effective prose route (see the
English reading setting requirement): the `Narrate` route SHALL transliterate it
into Cyrillic with the curated numeral readings, and the `Native` route SHALL
spell the reading in Latin words, replace the digits with the spelling and
annotate the replacement with a prose-Latin span (see Span annotation output), so
the English block is not split and the text matches what is spoken. On the
`Native` route, a four-digit value the Russian reader treats as a year
(1000–2199) SHALL use the year register — two two-digit pairs ("2024" → "twenty
twenty-four", "1905" → "nineteen oh five", "1900" → "nineteen hundred") —
while a round thousand keeps the cardinal ("2000" → "two thousand").

A decimal fraction with a comma and a physical unit SHALL read as a natural
quantity ("1,5 кг" → "полтора килограмма", "2,5 км" → "два с половиной
километра", "0,25 кг" → "ноль целых двадцать пять сотых килограмма").
The denominator SHALL agree with the numerator ("0,1" → "ноль целых одна
десятая", "2,25 кг" → "две целых двадцать пять сотых килограмма"). A bare
decimal written with a dot SHALL keep the technical register "точка" ("3.14" →
"три точка четырнадцать", "0.5" → "ноль точка пять"). A dot decimal with a
size unit SHALL keep the technical register and read the unit ("1.5em" → "один
точка пять эм"). A slash fraction SHALL read as a simple fraction ("1/2" →
"одна вторая", "2/3" → "две третьих"), and a Unicode mixed fraction SHALL
read naturally ("3½" → "три с половиной"). A leading minus or plus sign SHALL
read "минус"/"плюс" ("-5" → "минус пять", "−5" → "минус пять", "+5" → "плюс
пять"), with U+2212 treated as a minus.

A zero-padded token of three or more digits SHALL read digit by digit ("007" →
"ноль ноль семь") and stay a code, while an ordinary integer such as "404"
reads as a cardinal ("четыреста четыре"). A value above 999 999 999 999
SHALL read digit by digit instead of dropping high digits
("1000000000000" → "один ноль ноль ноль ноль ноль ноль ноль ноль ноль
ноль ноль ноль"). Digits adjacent to a letter, an
underscore or a dotted label SHALL not be claimed by the layer; those
fragments belong to the alphanumeric-token or address phases. A digit after a
prose slash SHALL be claimed unless the slash closes an all-caps abbreviation
token (`HTTP/2`) that the alphanumeric abbreviation phase reads whole; a slash
between prose words is punctuation, so `A/1` and `foo/2` read their digits
normally. An alphanumeric abbreviation token (all-caps or `IPv…`) with a dotted
version (`HTTP/1.1`, `HTTP2.0`, `IPv6.1`) SHALL read its dots as «точка» and stay
one token. A number
immediately before a terminal dot SHALL be read normally. Readings SHALL be
applied positionally over one snapshot so a span cannot corrupt another span
or a longer number.

The English-context rule SHALL apply to a numeric construct as a whole, not only
to a standalone integer: a number that owns a unit, percentage, currency, date,
time, version, range, reference or ordinal suffix SHALL be claimed as one span,
and the neighbour and sentence tests SHALL run against that span's boundaries
("the API grew 50%" reads the whole "50%" as English prose, while "Установи 5
кг." stays Russian). The construct reading SHALL be the English wording of the
whole construct (see Sizes, durations, and versions; Dates and times; Ranges and
percentages), transliterated into Cyrillic on the narrated route. A construct
outside those families — a phone number, a Roman numeral, a city abbreviation, a
comma decimal, a slash fraction or a pre-release version suffix — SHALL keep its
Russian reading.

On the `Native` route such a construct SHALL be spelled as Latin English
words, replace the source construct in the text and carry one prose-Latin span
(see Span annotation output), so the construct continues the English block; the
`Narrate` route SHALL transliterate it into Cyrillic and SHALL produce no
span. A construct outside those families SHALL keep its Russian reading on both
routes.

#### Scenario: Plain number

- GIVEN the input "Версия 3"
- WHEN the pipeline processes it with the reference profile
- THEN the number is read as "три"

#### Scenario: Number adjacent to a letter is skipped

- GIVEN a token like "v1" left over from earlier phases
- WHEN the pipeline processes it with the reference profile
- THEN the numeric span layer does not claim the digit next to the letter; the
  alphanumeric-token phase reads the whole token ("ви один")

#### Scenario: A digit after a prose slash is read

- GIVEN the inputs "метка A/1 в словаре" and "путь foo/2 в тексте"
- WHEN the pipeline processes them with the reference profile
- THEN the digits read as Russian numerals: "метка эй слэш один в словаре"
  and "путь фу слэш два в тексте"

#### Scenario: Dotted abbreviation versions read whole

- GIVEN the inputs "HTTP/1.1", "HTTP2.0" and "IPv6.1"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "эйч ти ти пи слэш один точка один", "эйч ти ти пи два
  точка ноль" and "ай пи ви шесть точка один"

#### Scenario: Ratio with a multi-digit number

- GIVEN the input "Счёт 10:1 в нашу пользу."
- WHEN the pipeline processes it with the reference profile
- THEN the output is "Счёт десять:один в нашу пользу." with both numbers read
  as whole number words

#### Scenario: Dot between digits remains a separator

- GIVEN a fragment like "3.14" that no earlier address or version phase consumed
- WHEN the pipeline processes it with the reference profile
- THEN the dot separates the digits inside one number and the fragment reads as
  one decimal, "три точка четырнадцать", never as two unrelated numbers

#### Scenario: Cardinal agrees with the head noun

- GIVEN the inputs "42 книги", "1 рубль" and "2 человека"
- WHEN the pipeline processes them with the reference profile
- THEN the numerals agree with the head nouns: "сорок две книги", "один
  рубль" and "два человека"

#### Scenario: Grouped digits are one number

- GIVEN the inputs "10 000 рублей" and "1 234,56"
- WHEN the pipeline processes them with the reference profile
- THEN each group belongs to its number: "десять тысяч рублей" and "одна
  тысяча двести тридцать четыре целых пятьдесят шесть сотых"

#### Scenario: A lone scale word drops the leading one

- GIVEN the inputs "1000", "1 500" and "1 000 000"
- WHEN the pipeline processes them with the reference profile
- THEN the scale word reads without the numeral: "тысяча", "тысяча пятьсот"
  and "миллион"

#### Scenario: Decimal with a physical unit reads naturally

- GIVEN the inputs "1,5 кг", "2,5 км" and "0,25 кг"
- WHEN the pipeline processes them with the reference profile
- THEN the fractions close into natural quantities: "полтора килограмма",
  "два с половиной километра" and "ноль целых двадцать пять сотых
  килограмма"

#### Scenario: Bare decimal keeps the technical register

- GIVEN the inputs "3.14" and "0.5"
- WHEN the pipeline processes them with the reference profile
- THEN they read with "точка": "три точка четырнадцать" and "ноль точка пять"

#### Scenario: Fractions

- GIVEN the inputs "1/2", "2/3" and "3½"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "одна вторая", "две третьих" and "три с половиной"

#### Scenario: Signed numbers

- GIVEN the inputs "-5", "−5" and "+5"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "минус пять", "минус пять" and "плюс пять"

#### Scenario: Zero-padded token is a code

- GIVEN the inputs "агент 007" and "ответ 404"
- WHEN the pipeline processes them with the reference profile
- THEN the code reads digit by digit and the ordinary integer as a cardinal:
  "агент ноль ноль семь" and "ответ четыреста четыре"

#### Scenario: Ratio with a colon

- GIVEN the input "Счёт 10:1 в нашу пользу."
- WHEN the pipeline processes it with the reference profile
- THEN the colon does not make a time and both sides read as whole number
  words: "Счёт десять:один в нашу пользу."

#### Scenario: Repeated numbers replaced independently

- GIVEN the input "42 42"
- WHEN the pipeline processes it with the reference profile
- THEN both numbers read as "сорок два сорок два" and neither replacement
  corrupts the other

#### Scenario: Number before a sentence-ending dot

- GIVEN the input "Встреча в 5."
- WHEN the pipeline processes it with the reference profile
- THEN the number reads as "пять" and the output is "Встреча в пять."

#### Scenario: English-context number on the native route

- GIVEN the TeraTTS profile and the input "In 2024 we shipped 3 releases."
- WHEN the pipeline processes it
- THEN the text is `In twenty twenty-four we shipped three releases.`, each
  reading carries a prose-Latin span with language `en`, and no digits, Russian
  numeral or language flip remain at the numbers

#### Scenario: English-context number on the narrated route

- GIVEN the Silero profile and the input "In 2024 we shipped 3 releases."
- WHEN the pipeline processes it
- THEN the numbers read as the English cardinals "two thousand twenty-four" and
  "three", transliterated into Cyrillic, and no span is emitted

#### Scenario: English-context number at the sentence start

- GIVEN the TeraTTS profile and the input "3 releases shipped."
- WHEN the pipeline processes it
- THEN the number reads in English even though the sentence starts with it

#### Scenario: Russian sentence with an English name keeps the number Russian

- GIVEN the reference profile and the input "Установи Python 3."
- WHEN the pipeline processes it
- THEN the number reads "три", because the sentence contains a Cyrillic word

#### Scenario: Identifier next to a number is not English prose

- GIVEN the TeraTTS profile and the input "getUserData 3"
- WHEN the pipeline processes it
- THEN the number keeps the Russian reading, because the identifier is not
  English prose

#### Scenario: English-context construct on the narrated route

- GIVEN the Silero profile and the input "The file is 100 MB."
- WHEN the pipeline processes it
- THEN the construct reads "уан хандрэд мегабайтс" and no Russian unit word
  appears

#### Scenario: English-context construct on the native route

- GIVEN the TeraTTS profile and the input "Version 1.2.3 shipped on 12.05.2024."
- WHEN the pipeline processes it
- THEN the version and the date read as Latin English words, each construct
  carries one prose-Latin span with language `en`, and no Russian word appears
  inside the sentence


### Requirement: Slash ratios without a simple fraction

A slash expression SHALL read every side as a whole number word when the
denominator has no simple-fraction name (outside 2–10), when a side does not fit
the cardinal range, or when the expression contains more than one slash:
`23/28` SHALL read «двадцать три слэш двадцать восемь», `13/22/24` SHALL read
«тринадцать слэш двадцать два слэш двадцать четыре», and neither raw digits nor
a literal `/` may survive in the narrated output. A side of three or more
digits with a leading zero SHALL read digit by digit instead of as a count. A
simple fraction (`1/2`,
`2/3`) SHALL keep its fraction reading. A decimal side SHALL keep its own
register: a comma decimal reads as a natural fraction («шестьдесят целых одна
десятая»), a dot decimal keeps the technical register («шестьдесят точка
один»), and the sides are joined with «слэш»; `60,1/65,6` SHALL read
«шестьдесят целых одна десятая слэш шестьдесят пять целых шесть десятых»,
`56,5/57,3` SHALL read «пятьдесят шесть с половиной слэш пятьдесят семь целых
три десятых», and `1/65,6` SHALL keep its denominator. A trailing percent,
unit, currency or scale SHALL agree with the final denominator as a count; a
decimal final side keeps its own decimal reading before the trailing construct,
except that a scale on a dot decimal final side uses the natural-fraction
reading.

#### Scenario: Unsupported denominator reads both numbers

- GIVEN the input "покрытием 23/28 = 82 %"
- WHEN the pipeline processes it with the reference profile
- THEN the output is "покрытием двадцать три слэш двадцать восемь равно
  восемьдесят два процента"

#### Scenario: Slash chain reads every side

- GIVEN the input "13/22/24"
- WHEN the pipeline processes it with the reference profile
- THEN the output is "тринадцать слэш двадцать два слэш двадцать четыре"

#### Scenario: A simple fraction keeps its name

- GIVEN the inputs "1/2" and "2/3"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "одна вторая" and "две третьих"

#### Scenario: Decimal sides keep their readings

- GIVEN the inputs "60,1/65,6" and "56,5/57,3"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "шестьдесят целых одна десятая слэш шестьдесят пять целых
  шесть десятых" and "пятьдесят шесть с половиной слэш пятьдесят семь целых
  три десятых"

#### Scenario: A decimal denominator keeps the slash

- GIVEN the input "1/65,6"
- WHEN the pipeline processes it with the reference profile
- THEN the output is "один слэш шестьдесят пять целых шесть десятых"

#### Scenario: Dot decimals keep the technical register

- GIVEN the input "60.1/65.6"
- WHEN the pipeline processes it with the reference profile
- THEN the output is "шестьдесят точка один слэш шестьдесят пять точка шесть"

#### Scenario: Decimal sides keep their trailing constructs

- GIVEN the inputs "1/65,6 %", "60,1/65,6 кг", "60.1/65.6 кг", "60,1/65,6 тыс." and
  "60.1/65.6 ₽"
- WHEN the pipeline processes them with the reference profile
- THEN they read as "один слэш шестьдесят пять целых шесть десятых процента",
  "шестьдесят целых одна десятая слэш шестьдесят пять целых шесть десятых
  килограмма", "шестьдесят точка один слэш шестьдесят пять точка шесть
  килограммов", "шестьдесят целых одна десятая слэш шестьдесят пять целых
  шесть десятых тысячи" and "шестьдесят точка один слэш шестьдесят пять точка
  шесть рублей"

#### Scenario: A dot decimal before a scale reads as a natural fraction

- GIVEN the input "60.1/65.6 тыс."
- WHEN the pipeline processes it with the reference profile
- THEN the output is "шестьдесят точка один слэш шестьдесят пять целых шесть
  десятых тысячи"

