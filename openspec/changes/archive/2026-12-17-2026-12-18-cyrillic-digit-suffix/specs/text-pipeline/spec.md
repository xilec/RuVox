## ADDED Requirements

### Requirement: Cyrillic letter-digit tokens

The pipeline SHALL recognize a token that mixes Russian Cyrillic letters and
ASCII digits (`1а`, `2ГИС`, `а1`) in the mixed-token phase alongside the Latin
letter-digit tokens.

When the active profile routes Latin prose `Narrate`, the token SHALL be
replaced by speakable Russian. It SHALL be split into maximal letter and digit
runs: a Cyrillic letter run SHALL be kept as written, because the engine reads
Cyrillic natively, and a digit run SHALL be read as Russian numerals. The
readings SHALL be joined with single spaces. The numeric phase SHALL NOT claim
only the digit of such a token, and the output SHALL contain no ASCII digit.

When the active profile routes Latin prose `Native`, the token SHALL survive
unchanged and SHALL be annotated as a code-identifier span carrying the
profile's native language; the number phase SHALL NOT split it.

#### Scenario: A digit glued to a lowercase Cyrillic letter is narrated

- GIVEN the input `Таблица 1а. Доколониальные города и Эфиопия` and the Silero
  profile
- WHEN the pipeline processes it
- THEN the output is `Таблица один а. Доколониальные города и Эфиопия` and
  contains no ASCII digit or Latin letter

#### Scenario: The reported GigaEdge line is readable

- GIVEN the input `**Таблица 1а. Доколониальные города и Эфиопия**` and the
  GigaEdge profile
- WHEN the pipeline processes it
- THEN the output is `Таблица один а. Доколониальные города и Эфиопия` and
  contains no ASCII digit or Latin letter

#### Scenario: A Cyrillic letter run before digits is narrated

- GIVEN the inputs `2ГИС ведет` and `а1` and the Silero profile
- WHEN the pipeline processes them
- THEN they read `два ГИС ведет` and `а один`

#### Scenario: Native route leaves and annotates the token

- GIVEN the input `1а и 2ГИС` and a profile that routes Latin prose `Native`
- WHEN the pipeline processes it
- THEN the text is unchanged and both tokens carry code-identifier spans with
  the profile's native language
