## MODIFIED Requirements

### Requirement: Operators and special symbols

The system SHALL replace the multi-character operators `===`, `!==`, `->`,
`=>`, `>=`, `<=`, `!=`, `==`, `&&`, `||` with their spoken forms ("===" →
"строго равно", "->" → "стрелка"), processing them longest-first via
`TRACKED_OPERATOR_KEYS`; a single `=` MUST NOT be replaced at this phase so
mathematical formulas stay intact. The system SHALL replace Greek letters
(`GREEK_LETTERS`), math symbols (`MATH_SYMBOLS`), and arrow symbols
(`ARROW_SYMBOLS`) with their Russian names, surrounded by spaces. A tilde
directly before a number SHALL be read as "около" ("~46" → "около 46").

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

Invariant: the text handed to an engine SHALL NOT contain a stray `<` or `>`
outside a native code-block span (those spans are restored after every
narrating phase, and the TeraTTS adapter neutralises their tag delimiters
before wrapping), and SHALL NOT contain a `+` other than a dictionary stress
mark. TeraTTS reads a `+` as the stress marker its frontend writes before a
stressed vowel, and it strips every `+` from the source words when it aligns
timestamps, so a stray one both misleads the model and breaks the word-count
alignment.

#### Scenario: Strict equality operator

- GIVEN the input "a === b"
- WHEN the pipeline processes it
- THEN the operator is read as "строго равно" and not as three separate
  equals signs

#### Scenario: Greek letters

- GIVEN the input "α = β"
- WHEN the pipeline processes it
- THEN the letters are read as "альфа" and "бета" and the single "=" is left
  for later phases, not consumed by the operator phase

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
