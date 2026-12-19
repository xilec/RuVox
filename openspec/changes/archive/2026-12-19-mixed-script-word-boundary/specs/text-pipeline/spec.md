## MODIFIED Requirements

### Requirement: Fixed phase order

The system SHALL execute normalization phases in a strictly fixed order
(`tts-normalize/src/pipeline/mod.rs`): BOM removal; fenced code blocks; quote
normalization; whitespace normalization; inline code; Markdown structure;
URLs/emails/IPs/paths; script-boundary separators; numeric spans; dash
normalization; operators; alphanumeric abbreviations; special symbols;
hyphenated dictionary keys; code identifiers; user-dictionary pre-pass; English
words; whitespace post-processing; span resolution.

The script-boundary phase SHALL insert a single space between a Latin letter
run and an adjacent Cyrillic letter after fenced code blocks, inline code, URLs,
emails, IPs and paths are consumed and before the numeric span phase, so a
fragment owned by an earlier phase is never split. It SHALL run for every
profile.

The numeric span phase SHALL own every numeric shape — sizes and durations,
dates and times, percentage ranges, percentages, ranges, versions,
leading-dot decimals, bare numbers, years, ordinals, money, phones and
reference numbers — in one scan. The size, date/time, percentage-range,
percentage, range, version, leading-dot-decimal and bare-number phases SHALL
NOT exist separately, so two numeric phases can never race for the same
digits.

The order is load-bearing: URLs, emails, IPs and file paths MUST be consumed
before the numeric span phase, because an address is one token whose reading
belongs to the URL/path normalizer and a dotted address ("192.168.0.1") must
not be scanned as a version number. Dash normalization MUST run after the
numeric span phase: a range keeps the dash the source used ("5–10"), and
replacing the dash earlier would make the numeric span overlap an
already-replaced range, which the tracked text drops as double processing.
Hyphenated dictionary keys MUST be resolved on the whole token before
code-identifier splitting (so a whole-token entry wins over its own parts and
over built-in tables, on both the narrating and the native identifier route),
code identifiers MUST be split before English words, the user-dictionary
pre-pass MUST run after code-identifier splitting (so single-token entries
apply to split parts of identifiers, never to whole identifiers) and before
English-word resolution (so user entries win over every built-in table),
abbreviations MUST be resolved before transliteration, and multi-character
operators MUST be processed longest-first.

The hyphenated-key phase SHALL be skipped when the dictionary has no key with a
hyphen, so a dictionary of plain words leaves the output byte-identical and
costs no extra scan.

The numeric span phase SHALL run only when the profile expands digits. With
`units: Native` it SHALL NOT claim a construct that carries a unit,
percentage, currency or scale word, so the digits stay with the symbol. The
span resolution phase SHALL run last, after the final trim, so that every span
range refers to the text the engine will receive. A gated phase that the
profile declines SHALL be skipped without changing the order of the phases
that do run, and skipping it SHALL NOT let a later phase consume its fragment.

#### Scenario: IP address is not split into numbers

- GIVEN the input "Пинг 192.168.1.1"
- WHEN the pipeline processes it with the reference profile
- THEN the address is claimed by the URL/email/IP/path phase before the
  numeric span phase runs, and is read as "сто девяносто два точка сто
  шестьдесят восемь точка один точка один" instead of four unrelated numbers

#### Scenario: Version is read as a whole

- GIVEN the input "версия v2.3.1"
- WHEN the pipeline processes it with the reference profile
- THEN the numeric span phase reads the whole version as "два точка три точка
  один" and no digit of it is read separately

#### Scenario: Decimal percentage is not consumed by the version phase

- GIVEN the input "Рост на 12.5% за квартал."
- WHEN the pipeline processes it with the reference profile
- THEN the percentage is read as "двенадцать точка пять процентов" and no
  bare "%" remains in the output

#### Scenario: Percentage range is read as a whole

- GIVEN the input "Рост на 10-20% за квартал"
- WHEN the pipeline processes it with the reference profile
- THEN the span is classified as a percentage range in the same scan and reads
  "Рост на от десяти до двадцати процентов за квартал", with neither a bare
  dash nor a bare "%" left in the output

#### Scenario: Dash normalization runs after the numeric span phase

- GIVEN the input "5–10 кг" with an en dash
- WHEN the pipeline processes it with the reference profile
- THEN the numeric span owns the source en dash and reads "от пяти до десяти
  килограммов", and no en dash remains in the output

#### Scenario: camelCase split before English processing

- GIVEN the input "getUserData"
- WHEN the pipeline processes it with the reference profile
- THEN the identifier is split by the code-identifier phase into "гет юзер
  дата" instead of being transliterated as one opaque word

#### Scenario: Hyphenated dictionary entry wins before the identifier split

- GIVEN the entry `e-mail → имейл` and the input "напиши e-mail"
- WHEN the pipeline processes it with the reference profile
- THEN the output reads "напиши имейл" and the token is never split into
  identifier parts that would read "и мэйл"

#### Scenario: Empty user dictionary leaves output unchanged

- GIVEN an empty user dictionary and any input from the existing golden
  fixtures
- WHEN the pipeline processes it
- THEN the output is byte-identical to the output without the dictionary
  feature

#### Scenario: Span resolution runs after the final trim

- GIVEN an input whose normalized text has leading and trailing whitespace
- WHEN the pipeline processes it
- THEN every span range lies within the trimmed text and ends before its
  codepoint count

### Requirement: Shared, gated and adapter blocks

Every normalization rule SHALL have exactly one owner, and that owner SHALL run
at most once per fragment. The owners SHALL be:

- **Shared blocks** (run for every profile, because they decide structure or
  identify fragments rather than pronunciation): BOM removal, quote and dash
  normalization, whitespace normalization, Markdown structure, extraction of
  fenced code blocks, inline code, URLs/emails/IPs/paths, script-boundary
  separators, operators, special symbols, user-dictionary application,
  punctuation post-processing, and the final trim.
- **Gated blocks** (run only when the profile or the resolved English reading
  asks): the Latin prose block (transliteration, term dictionary,
  abbreviations, single-letter naming) whenever the effective prose route is
  `Narrate`, and the Russian narration of an identifier when the profile routes
  it `Narrate`; digit expansion — numbers, dates, times, ranges, versions,
  leading-dot decimals and tilde-approximation — for `digits: Expanded`; unit
  expansion — sizes, percentages and percentage ranges — for
  `units: Expanded`; chunking (see `text-chunking`).
- **Adapter steps** (performed by the engine implementation, never by the
  pipeline): filtering against the engine charset, collapsing newlines before a
  model tokenizer that cannot handle them, rendering markup around native
  spans, and issuing the synthesis calls. Stress rendering is the next
  consumer of this boundary and arrives with its own change (#312).

The gated number and unit blocks SHALL be skipped as a whole when the profile
declares the corresponding capability `Native`: a skipped block SHALL leave its
fragment untouched, and no other block SHALL re-process it.

#### Scenario: Gated digits block leaves a number untouched

- GIVEN a profile with `digits: Native`
- WHEN the pipeline processes "42 сервера"
- THEN the output contains "42" unchanged and the number phase did not run on it

#### Scenario: Units and digits are independent

- GIVEN a profile with `digits: Expanded` and `units: Native`
- WHEN the pipeline processes "рост 12.5% и 42 сервера"
- THEN "42" is read as "сорок два" while "12.5%" stays as it is, sign included

#### Scenario: A number is not split from its unit sign

- GIVEN a profile with `units: Native`
- WHEN the pipeline runs its number block on "рост 50%"
- THEN the number is left untouched: "50" is not read on its own, because the
  unit phase that owns the fragment did not run and the "%" would be stranded

#### Scenario: Nothing is applied twice

- GIVEN any profile and a text that reaches the transliteration block
- WHEN the pipeline processes it
- THEN applying the pipeline a second time to its output changes nothing that
  the first run produced (transliteration and number expansion are idempotent),
  and fragments already narrated are not re-read by a later phase

#### Scenario: Adapter step is not a pipeline phase

- GIVEN a profile whose engine drops codepoints outside its alphabet
- WHEN the pipeline processes a text containing such a codepoint
- THEN the pipeline does not remove it; the adapter filters it

A profile-level assertion that the output already fits the declared alphabet is
not part of this change: the Silero alphabet lives in the model bundle
(`frontend.json`, loaded only when `SILERO_NATIVE_BUNDLE` is set), so the check
belongs to the bundle-gated engine suite. `charset` is declared data that no
pipeline phase reads.

## ADDED Requirements

### Requirement: Script boundary between Latin and Cyrillic

A run of Unicode Latin letters (including accented letters and attached
combining marks) directly adjacent to a run of Cyrillic letters (including
decomposed and extended Cyrillic letters and their attached combining marks)
SHALL be a word boundary. Before any phase that scans word boundaries, the
pipeline SHALL insert one space between the two runs, so a Latin word glued to
Cyrillic (`столкновенияExport`) is not one opaque token. The split SHALL run
after URLs, emails, IPs, file paths, inline code and fenced code blocks have
been consumed, so a fragment owned by an earlier phase is never split; an
inserted space at the edge of that phase's reading does not split the fragment.

After the split, the Latin run SHALL follow the effective prose route: on a
`Narrate` profile it SHALL be read by the existing identifier, dictionary,
alphanumeric-abbreviation and English phases, so no ASCII Latin letter of the
run reaches an alphabet-gated engine (`столкновенияExport to Sheets` reads
«столкновения экспорт то шитс»); on a `Native` profile it SHALL keep its
spelling, be separated from the Cyrillic run, and carry a prose-Latin span.
Cyrillic letters SHALL NOT be rewritten by this phase.

#### Scenario: Reported Latin word glued to Cyrillic is narrated

- GIVEN the input "2. Четыре типичных исхода этого столкновенияExport to Sheets"
  and the GigaEdge profile
- WHEN the pipeline processes it
- THEN the output has `столкновения экспорт то шитс` and contains no Latin letter

#### Scenario: A Latin run before Cyrillic is separated too

- GIVEN the input "Exportстолкновения" and the GigaEdge profile
- WHEN the pipeline processes it
- THEN the output is "экспорт столкновения"

#### Scenario: Glued identifiers and abbreviations use their existing readings

- GIVEN the inputs "словоgetUserData" and "сетьIPv6" and the GigaEdge profile
- WHEN the pipeline processes them
- THEN they read "слово гет юзер дата" and "сеть ай пи ви шесть"

#### Scenario: An accented Latin word glued to Cyrillic is narrated

- GIVEN the input "столкновенияSociété" and the GigaEdge profile
- WHEN the pipeline processes it
- THEN the output is "столкновения сосит" and contains no Latin letter or
  combining mark

#### Scenario: Native route keeps the Latin word and annotates it

- GIVEN the input "столкновенияExport to Sheets" and the TeraTTS profile
- WHEN the pipeline processes it
- THEN the text is "столкновения Export to Sheets" and `Export`, `to` and
  `Sheets` each carry a prose-Latin span

#### Scenario: A separator sits at the edge of an earlier reading

- GIVEN the inputs "Export`foo`" and "Export&#1080;" and the GigaEdge profile
- WHEN the pipeline processes them
- THEN the outputs are "экспорт фу" and "экспорт и", with `Export` narrated in
  both and neither earlier fragment split

#### Scenario: Decomposed and extended Cyrillic neighbours are boundaries

- GIVEN the inputs "слова́Export" and "ꙀExport" and the GigaEdge profile
- WHEN the pipeline processes them
- THEN the outputs are "слова́ экспорт" and "Ꙁ экспорт", so the Latin run is
  narrated even when the Cyrillic side carries a combining mark or belongs to
  the extended Cyrillic script
