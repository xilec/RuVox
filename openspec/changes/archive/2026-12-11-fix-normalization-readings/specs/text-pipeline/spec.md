## MODIFIED Requirements

### Requirement: Operators and special symbols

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

Invariant: the text handed to an engine SHALL NOT contain a stray `<`, `>`,
`+`, `/` or `=` outside a native code-block span (those spans are restored
after every narrating phase, and the TeraTTS adapter neutralises their tag
delimiters before wrapping), and SHALL NOT contain a `+` other than a
dictionary stress mark. TeraTTS reads a `+` as the stress marker its frontend
writes before a stressed vowel, and it strips every `+` from the source words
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

#### Scenario: Shell redirect is narrated

- GIVEN the input "grep -r key /root/.ssh 2>/dev/null"
- WHEN the pipeline processes it with any engine profile
- THEN the redirect's `>` is read as "больше" and the normalized text
  contains no `<` or `>`; under `silero`, `piper` and `teratts` the whole
  fragment reads "два больше слэш дев слэш налл", while
  `native_en` keeps the digit native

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

### Requirement: Letter-digit tokens

The pipeline SHALL recognize a token that mixes ASCII Latin letters and digits
(`p95`, `v2`, `x86`, `sha256`, `H264`, `3d`) in the English-word phase.

When the active profile routes Latin prose `Narrate`, the token SHALL be
replaced by speakable Cyrillic. A curated whole-token reading SHALL win when
one exists (`mp3` → "эм пэ три"). Otherwise the token SHALL be split into
maximal letter and digit runs, and each run SHALL be read by its existing
owner: a single letter by its letter name, a curated code word by its
`CODE_WORDS` reading, any other letter run by the English-word resolution
order, and a digit run as Russian numerals. The readings SHALL be joined with
single spaces, and the output SHALL contain no ASCII Latin letters.

A token made only of ASCII hex characters (`0-9a-f`, either case) with at
least six characters, at least one digit and at least one letter is a commit
hash, not a number with a unit. Such a token SHALL be read character by
character instead of being split into runs: each digit reads as its numeral
name («ноль», «пять»), each letter as its letter name from `LETTER_NAMES`
(«си», «и», «эф»), and the readings are joined with single spaces. The whole
token SHALL be treated as one unit — `50c6792` reads «пять ноль си шесть семь
девять два», never «пятьдесят си шесть тысяч семьсот девяносто два». A token
that is all digits, or all letters, or contains a character outside `[0-9a-f]`
SHALL NOT match this rule and keeps the split reading.

When the active profile routes Latin prose `Native`, the token SHALL survive
unchanged and SHALL be annotated as a code-identifier span carrying the
profile's native language; the number phase SHALL NOT split it.

A mixed-case token (`getUserData2`) SHALL remain owned by the identifier phase
and SHALL NOT be split by this rule.

#### Scenario: Lowercase token is narrated

- GIVEN the input `p95` and the Silero profile
- WHEN the pipeline processes it
- THEN the output is `пи девяносто пять` and contains no Latin letters

#### Scenario: Curated whole-token reading wins

- GIVEN the input `mp3` and the Silero profile
- WHEN the pipeline processes it
- THEN the output is `эм пэ три`, not a split reading

#### Scenario: Code-word letter run is used

- GIVEN the input `sha256` and the Silero profile
- WHEN the pipeline processes it
- THEN the letter run reads `ша` and the digits read `двести пятьдесят шесть`

#### Scenario: A hex hash reads per character

- GIVEN the input `50c6792` and the Silero profile
- WHEN the pipeline processes it
- THEN the output is `пять ноль си шесть семь девять два`, not a number
  followed by a unit reading

#### Scenario: An all-digit token is not a hash

- GIVEN the input `506792` and the Silero profile
- WHEN the pipeline processes it
- THEN the digits read as one number (`пятьсот шесть тысяч семьсот девяносто
  два`), because a hash needs at least one letter

#### Scenario: Native route leaves and annotates the token

- GIVEN the input `p95 и sha256` and a profile that routes Latin prose `Native`
- WHEN the pipeline processes it
- THEN the text is unchanged and both tokens carry code-identifier spans with
  the profile's native language

#### Scenario: Mixed-case identifier is not split

- GIVEN the input `getUserData2` and the Silero profile
- WHEN the pipeline processes it
- THEN the new letter-digit rule does not split it; the identifier phase keeps
  ownership
