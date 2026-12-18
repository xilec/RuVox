## MODIFIED Requirements

### Requirement: Fragment route

The profile SHALL decide, per fragment kind, who reads the fragment:
`Narrate` turns the fragment into Russian text inside the pipeline (the
compensation a Russian-only engine needs); `Native` leaves the fragment intact
and lets the adapter read it in its own language.

The route SHALL cover two kinds: a code identifier (including identifiers
split out of identifiers, per the existing code-identifier requirement), and a
fenced code block. A Latin run in prose SHALL NOT be a profile route: the
profile declares only whether the engine can read it
(`reads_latin_natively`), and the user's English reading setting decides
whether it should (see the English reading setting requirement). Abbreviations
and URLs/emails SHALL NOT carry their own route until evidence for one exists;
the route struct SHALL grow one field per kind when that evidence arrives.

The Latin prose block is one unit of compensation for a Russian-only reader:
transliteration, the built-in term dictionary, abbreviation readings and
single-letter naming SHALL all be gated by the effective prose route together,
because a single route cannot honestly claim that an engine reads "Kubernetes"
natively but needs "API" spelled out in Cyrillic.

URLs and emails SHALL keep their structural narration regardless of the prose
route: their reading is punctuation words ("точка", "слэш"), not a
transliteration of a prose word. Reading them natively needs a route of their
own (#311).

The code-block route SHALL apply only in the read narration mode (see the
fenced code block requirement). In brief mode a `Native` block is still
announced, because the mode is the user's decision not to read code at all,
and the route only chooses the reader.

A fragment routed `Native` SHALL be annotated (see the span requirement) and
SHALL NOT be rewritten by any narrating phase. A fragment routed `Narrate`
SHALL NOT be annotated as native, and SHALL NOT be presented to the adapter as
something to read. A native identifier SHALL stay verbatim even when the
effective prose route is `Narrate`: the identifier route is the profile's
decision and the English block SHALL NOT re-read it. Native routing covers
Latin letters only: when the profile expands digits (`digits: Expanded`), a
token containing a digit SHALL be narrated as specified by the letter-digit
tokens requirement instead of staying verbatim, because the model alphabet has
no digit.

#### Scenario: Identifier routed Native survives verbatim

- GIVEN a profile with the identifier route set to `Native`
- WHEN the pipeline processes "Вызови getUserData() через API"
- THEN "getUserData" stays Latin in the output, carries an identifier span with
  its language, and no Russian reading of it is emitted

#### Scenario: Prose Latin run routed Native survives verbatim

- GIVEN a profile that reads Latin natively and the effective prose route
  `Native`
- WHEN the pipeline processes "Kubernetes нужен кластер"
- THEN "Kubernetes" stays Latin and is annotated as a native prose run

#### Scenario: Native identifier survives a narrated prose route

- GIVEN a profile that reads Latin natively and routes identifiers `Native`,
  and the English reading setting `narrated`
- WHEN the pipeline processes "Kubernetes и getUserData()"
- THEN "Kubernetes" is transliterated with no native span, while "getUserData"
  stays Latin and carries an identifier span

#### Scenario: Digit-bearing native fragment is narrated

- GIVEN the TeraTTS profile, which routes Latin prose and identifiers `Native`
  and expands digits
- WHEN the pipeline processes "C602 и Wav2Vec2 и getUserData"
- THEN "C602" and "Wav2Vec2" are narrated with no digit or Latin letter left
  and carry no native span, while "getUserData" stays Latin and carries an
  identifier span

#### Scenario: Code block routed Native survives verbatim

- GIVEN a profile with the code-block route set to `Native`, English among its
  languages, and the read mode
- WHEN the pipeline processes a text containing
  "```rust\nlet x = 42;\nif x == 0 { return; }\n```"
- THEN the output contains "let x = 42; if x == 0 { return; }" — the digit and
  the operator are not read in Russian — and a code-block span with language
  `en` covers that text

#### Scenario: Brief mode outranks a Native code route

- GIVEN a profile with the code-block route set to `Native` and the brief mode
- WHEN the pipeline processes the same text
- THEN the block is replaced with the announcement and carries no native span

#### Scenario: Narrating profile transliterates as today

- GIVEN the reference (Silero) profile
- WHEN the pipeline processes "Вызови getUserData() через API"
- THEN the output is "Вызови гет юзер дата() через эй пи ай" and no native span
  is produced

#### Scenario: Unrouted kinds keep their structural narration

- GIVEN a profile that routes identifiers and code blocks `Native`
- WHEN the pipeline processes a text containing a URL and an email
- THEN those fragments are narrated in Russian exactly as today

#### Scenario: Abbreviations follow the prose route

- GIVEN a profile that reads Latin natively and the effective prose route
  `Native`
- WHEN the pipeline processes "API нужен отдельно"
- THEN "API" stays Latin, because abbreviation reading is part of the same
  compensation as transliteration and no separate route exists yet

### Requirement: Letter-digit tokens

The pipeline SHALL recognize a token that mixes ASCII Latin letters and digits
(`p95`, `v2`, `x86`, `sha256`, `H264`, `3d`) in the English-word phase.

When the active profile expands digits (`digits: Expanded`), the token SHALL be
replaced by speakable Russian on every prose route, including `Native`. A
curated whole-token reading SHALL win when one exists (`mp3` → "эм пэ три").
Otherwise the token SHALL be split into maximal letter and digit runs, and each
run SHALL be read by its existing owner: a single letter by its letter name, a
curated code word by its `CODE_WORDS` reading, any other letter run by the
English-word resolution order, and a digit run as Russian numerals. The
readings SHALL be joined with single spaces, and the output SHALL contain no
ASCII Latin letters or digits for the token.

A token whose letter run mixes letter cases and ends with a digit run (`Qwen4`,
`Web3`, `getUserData2`, `ChatGPT4`), and an all-caps run followed by a digit run
and a lower-case tail (`GPT4o`), SHALL be owned by the identifier phase instead
of the letter-digit split: the token SHALL read as its identifier parts joined
with single spaces plus the digit run as Russian numerals (`Qwen4` → «квен
четыре», `getUserData2` → «гет юзер дата два»). A dot between two digit runs of
the suffix SHALL read as «точка» (`Qwen2.5` → «квен два точка пять»). The
letter-digit split SHALL NOT own a token that matches either shape, and the
output for it SHALL contain no ASCII Latin letters or digits.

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

When the active profile expands digits, a token that mixes letters and digits
SHALL NOT survive verbatim even when the active profile routes Latin prose and
identifiers `Native` (`TeraTTSv2`): the model alphabet has no digit, so the
token SHALL be narrated as on the `Narrate` route and SHALL NOT receive a
native code-identifier or prose-Latin span. This covers the mixed-token shapes
above and digit-bearing identifiers owned by the identifier phase (`Wav2Vec2`,
`getUserData2`, `UTF-8`, `GLM-5`, `my_app2`, `b7cd7a19`): the identifier route
SHALL leave verbatim and annotate only identifiers without digits.

When the active profile leaves digits `Native`, a digit run SHALL be left as
written: on a `Narrate` prose route the letter runs are narrated and the digits
survive (`p95` → «пи 95»); on a `Native` prose route the token SHALL survive
unchanged and SHALL be annotated as a code-identifier span carrying the
profile's native language, and the number phase SHALL NOT split it. A
mixed-case token with a digit suffix (`Qwen4`, `getUserData2`) and an all-caps
run with a lower-case tail (`GPT4o`) SHALL be annotated the same way.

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

- GIVEN the input `p95 и sha256` and a profile with `digits: Native` that
  routes Latin prose `Native`
- WHEN the pipeline processes it
- THEN the text is unchanged and both tokens carry code-identifier spans with
  the profile's native language

#### Scenario: Digits Native on a narrating route leaves the digit run

- GIVEN the input `p95` and a profile with `digits: Native` that routes Latin
  prose `Narrate`
- WHEN the pipeline processes it
- THEN the output is `пи 95`: the letter run is narrated and the digits stay as
  written

#### Scenario: TeraTTS reads the reported letter-digit token

- GIVEN the TeraTTS profile and the input `Taylor C602`
- WHEN the pipeline processes it
- THEN the output is `Taylor си шестьсот два`: `Taylor` stays Latin with a
  prose-Latin span, `C602` becomes Russian with no digit, and no native span
  covers it

#### Scenario: TeraTTS reads digit-bearing identifiers

- GIVEN the TeraTTS profile and the input `Wav2Vec2, getUserData2 и getUserData`
- WHEN the pipeline processes it
- THEN the two digit-bearing identifiers read `вав два век два` and `гет юзер
  дата два` with no digit or Latin letter left and no native span, while
  `getUserData` stays Latin and carries an identifier span

#### Scenario: TeraTTS reads Cyrillic and accented letter-digit tokens

- GIVEN the TeraTTS profile and the input `1а и Société2`
- WHEN the pipeline processes it
- THEN the output is `один а и сосит два` with no digit or Latin letter left
  for either token and no native span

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

- GIVEN the input `Qwen4 и getUserData2` and a profile with `digits: Native`
  that routes Latin prose `Native`
- WHEN the pipeline processes it
- THEN the text is unchanged and both tokens carry code-identifier spans with
  the profile's native language
