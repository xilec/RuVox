## MODIFIED Requirements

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

A token whose letter run mixes letter cases and ends with a digit run (`Qwen4`,
`Web3`, `getUserData2`, `ChatGPT4`), and an all-caps run followed by a digit run
and a lower-case tail (`GPT4o`), SHALL be owned by the identifier phase instead
of the letter-digit split: the token SHALL read as its identifier parts joined
with single spaces plus the digit run as Russian numerals (`Qwen4` → «квен
четыре», `getUserData2` → «гет юзер дата два»). A dot between two digit runs of
the suffix SHALL read as «точка» (`Qwen2.5` → «квен два точка пять»). The
letter-digit split SHALL NOT own a token that matches either shape, and the
output for it SHALL contain no ASCII Latin letters.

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
profile's native language; the number phase SHALL NOT split it. A mixed-case
token with a digit suffix (`Qwen4`, `getUserData2`) and an all-caps run with a
lower-case tail (`GPT4o`) SHALL be annotated the same way.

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
- THEN the identifier phase reads it as `гет юзер дата два` and the
  letter-digit split does not own it

#### Scenario: A capitalised name with a version digit is narrated

- GIVEN the input `Qwen4` and the Silero profile
- WHEN the pipeline processes it
- THEN the output is `квен четыре` and contains no Latin letters or digits

#### Scenario: An all-caps run with a lower-case tail is narrated

- GIVEN the input `GPT4o` and the Silero profile
- WHEN the pipeline processes it
- THEN the output is `джи пи ти четыре о`

#### Scenario: A version dot inside the suffix is spoken

- GIVEN the input `Qwen2.5` and the Silero profile
- WHEN the pipeline processes it
- THEN the output is `квен два точка пять`

#### Scenario: The native route keeps and annotates a mixed-case token

- GIVEN the input `Qwen4 и getUserData2` and a profile that routes Latin prose
  `Native`
- WHEN the pipeline processes it
- THEN the text is unchanged and both tokens carry code-identifier spans with
  the profile's native language
