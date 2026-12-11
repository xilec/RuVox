## REMOVED Requirements

### Requirement: Operators and special symbols
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Input length limit
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Engine text profile
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Span annotation output
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Markdown tables
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

## ADDED Requirements

### Requirement: Pipeline profiles exclude Piper
The normalizer's profile registry SHALL NOT expose a Piper profile. Oversized-input scenarios that previously described Piper's bounded chunks SHALL instead describe the remaining in-process engines.

#### Scenario: oversized input uses a remaining engine
- **GIVEN** an input over 100000 characters and an active remaining engine
- **WHEN** the text is ingested
- **THEN** normalization proceeds under that engine's profile with no Piper-specific branch

### Requirement: Operators and special symbols (Piper retired)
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

### Requirement: Input length limit (Piper retired)
The pipeline SHALL NOT impose a length-based rejection: input of any length
SHALL be accepted and normalized in full without truncation, regardless of the
active TTS engine. Inference-side memory safety is owned by the TTS engines,
which synthesize long text in bounded chunks (see the `silero-native-engine`
with input length.

#### Scenario: Input at the limit is fully normalized

- GIVEN an input of exactly 100 000 codepoints
- WHEN the pipeline processes it
- THEN the whole input is normalized with no content dropped

#### Scenario: Oversized input is normalized when Silero is active

- GIVEN the active TTS engine is Silero and an input longer than 100 000
  codepoints
- WHEN the pipeline processes it
- THEN the whole input is normalized with no content dropped and no
  length-based rejection occurs

### Requirement: Engine text profile (Piper retired)
The system SHALL describe what each engine can read in a data-only text
profile containing: the language codes the engine accepts natively; whether the
engine reads Latin prose natively (`reads_latin_natively`); the fragment route
for identifiers and fenced code blocks (see the next requirement); whether the
engine reads digits natively; whether it reads units natively; its stress
support (`None`, `Auto`, `Manual`); and the codepoints it accepts (`Any` or an
explicit alphabet).

The profile SHALL contain no behavior — no callbacks, no trait objects — and
SHALL be reachable two ways: from an engine instance through
`TtsEngine::text_profile()`, and from the static per-engine registry that the
application owns and that the pipeline and tests use without an engine in hand.
Each profile SHALL be declared next to the engine's text code — in the engine
crate, or in the application adapter module for an engine without a Rust crate
profile for every `EngineKind` variant by re-exporting those declarations.

Chunking limits, pause policy and markup syntax SHALL NOT be fields of
`TextProfile`: the engine owns how it splits and tags the text it receives, and
declares that planning data next to the same text code (see `text-chunking`).

Invariant: `reads_latin_natively` SHALL require `"en"` among the profile's
languages — the flag promises a native English reading, and a profile that
cannot name the language it reads has no way to annotate the fragment.

Invariant: a profile that routes an identifier or a fenced code block `Native`
SHALL list at least one language other than Russian; declaring a native reading
without a language to read it in is a specification error, not a runtime state.
The first non-Russian language is also the language a native span carries.

Invariant: `units: Expanded` SHALL require `digits: Expanded` — a unit reading
spells its number out ("пятьдесят процентов"), so the pipeline cannot expand a
unit while the engine reads the number.

Invariant: `identifier: Native` SHALL require `reads_latin_natively` — an
engine that reads identifiers natively reads Latin by definition, so a profile
may not claim the identifier route without the capability that justifies it.

A profile that violates an invariant SHALL be rejected by `TextProfile::validate`
rather than handled at runtime.

#### Scenario: Every engine kind has a profile

- GIVEN the registry
- WHEN it is asked for each `EngineKind` variant
- THEN a profile is returned for every variant, and the profiles differ only
  where the engines genuinely differ

#### Scenario: Native routing requires a non-Russian language

- GIVEN a profile with `code_block: Native` and `languages: ["ru"]`
- WHEN the profile invariants are checked
- THEN the check fails
- AND a profile with only `identifier: Native` and `languages: ["ru"]` fails
  the same way

#### Scenario: Native Latin capability requires English

- GIVEN a profile with `reads_latin_natively: true` and `languages: ["ru"]`
- WHEN the profile invariants are checked
- THEN the check fails, because the profile promises a language it does not
  list
- AND the same profile with `languages: ["ru", "en"]` is accepted

#### Scenario: Incoherent profile combinations are rejected

- GIVEN a profile with `digits: Native` and `units: Expanded`
- WHEN the profile invariants are checked
- THEN the check fails, because a unit reading needs the number in words
- AND a profile with `identifier: Native` and `reads_latin_natively: false`
  fails too

#### Scenario: Native code without native prose is valid

- GIVEN a profile with `code_block: Native`, `identifier: Narrate`,
  `reads_latin_natively: false` and a non-Russian language
- WHEN the profile invariants are checked
- THEN the profile is accepted, because code reading and Latin prose reading
  are independent capabilities

#### Scenario: Profile is data, not behavior

- GIVEN a profile value
- WHEN it is copied, serialized for a generation snapshot, or compared
- THEN no closure, engine handle or I/O is involved

### Requirement: Span annotation output (Piper retired)
The pipeline output SHALL carry, besides the normalized text and its
`CharMapping`, a list of span annotations. Each span SHALL state its kind (code
identifier, prose Latin run, fenced code block, dictionary override), its
language when the fragment is native, and its range (see `position-mapping`
for the coordinate space and the invariants).

A fragment SHALL be annotated only when the pipeline leaves it to the engine: a
prose Latin run only under the effective prose route `Native` (see the English
reading setting requirement), an identifier or a code block only when the
profile routes its kind `Native`; a narrated fragment SHALL produce no native
span. The span's language SHALL be the non-Russian language the profile
no language and SHALL stay Russian regardless of the prose route. A native
code-block span SHALL cover exactly the code text handed to the engine.

An English-context number on the `Native` route SHALL be replaced with the Latin
spelling of its reading and SHALL carry a prose-Latin span with the profile's
native language over the replacement; the mapping SHALL map every spelled word
back to the source digits; the `Narrate` route SHALL produce no span for it.

An English-context numeric construct on the `Native` route SHALL likewise be
replaced with its Latin English reading and SHALL carry one prose-Latin span
over the whole replacement; the mapping SHALL map every spelled word back to the
source construct range, and the `Narrate` route SHALL transliterate the
construct and SHALL produce no span for it.

Annotations SHALL express decisions, never markup: no span SHALL contain tag
syntax, and the normalized text SHALL remain the exact synthesis input.

#### Scenario: Dictionary override in a narrating profile

- GIVEN the reference profile and a user dictionary entry that rewrites a
  standalone Latin token
- WHEN the pipeline processes a text containing that token
- THEN a dictionary-override span covers the replacement in the output

An override applied *inside* a narrated identifier is not annotated
separately: the identifier phase replaces the whole identifier as one unit, so
its `char_map` entry maps every replacement codepoint to the whole original
identifier. Producing a part-level span would require part-wise replacement and
would change the mapping of every identifier in the corpus — that is #308's
territory, and this change keeps the mapping stable.

#### Scenario: Native prose and identifier spans

- GIVEN a profile that reads Latin natively and the effective prose route
  `Native`
- WHEN the pipeline processes `Kubernetes и getUserData()`
- THEN `Kubernetes` carries a prose-Latin span with language `en` and
  `getUserData` carries a code-identifier span with language `en`

#### Scenario: Narrated prose keeps the identifier span

- GIVEN a profile that reads Latin natively and routes identifiers `Native`,
  and the English reading setting `narrated`
- WHEN the pipeline processes `Kubernetes и getUserData()`
- THEN no prose-Latin span is produced, and the output still carries the
  code-identifier span over the verbatim `getUserData`

#### Scenario: Native code-block span

- GIVEN the TeraTTS profile, the read mode and a text containing a fenced
  code block
- WHEN the pipeline processes it
- THEN one code-block span with language `en` covers exactly the code text in
  the output, and no prose or identifier span overlaps it

#### Scenario: Narrating profile emits no native spans

- GIVEN the Silero profile
- WHEN the pipeline processes the same text
- THEN every Latin fragment is transliterated and no span carries a language

#### Scenario: No markup leaks into the text

- GIVEN any profile and any fixture
- WHEN the pipeline processes it
- THEN the normalized text contains no tag inserted by the pipeline, and every
  span range falls inside the text

#### Scenario: English-context number on the native route is annotated

- GIVEN the TeraTTS profile and the input "In 2024 we shipped 3 releases."
- WHEN the pipeline processes it
- THEN each reading carries a prose-Latin span with language `en`, the spans do
  not overlap the surrounding prose spans, and every spelled word maps back to
  the source digit range

#### Scenario: English-context construct on the native route is annotated

- GIVEN the TeraTTS profile and the input "The API grew 50%."
- WHEN the pipeline processes it
- THEN "50%" reads "fifty percent", one prose-Latin span with language `en`
  covers the whole replacement, and every spelled word maps back to the source
  range

### Requirement: Markdown tables (Piper retired)
The system SHALL recognize a Markdown table block by its delimiter row
(`|---|:---:|`, with or without outer pipes) and SHALL NOT narrate the
delimiter row. Each remaining row SHALL be rewritten as one sentence: the first
cell is the row label followed by a full stop, the other cells follow as one
semicolon-separated group, and the row ends with a full stop. A trailing
colon, comma or semicolon on the label SHALL be dropped before the full stop is
added.

The rewrite SHALL touch only structural characters — the delimiter row, the
pipes, the spaces around them and the line's leading and trailing whitespace —
so cell text still passes through the later numeric, English and dictionary
phases exactly as the same text in prose. A line that contains a pipe but is
not followed by a delimiter row SHALL be left unchanged.

#### Scenario: Table row reads as label and values

- GIVEN the Markdown input "| Движок | Качество |\n|---|---|\n| GigaEdge | 83 | 73 |"
- WHEN the pipeline processes it with a profile that expands digits
- THEN the delimiter row is gone and the output is
  "Движок. Качество.\nGigaEdge. восемьдесят три; семьдесят три."

#### Scenario: Alignment colons in the delimiter row

- GIVEN the Markdown input "| A | B |\n|:---|---:|\n| 1 | 2 |"
- WHEN the pipeline processes it
- THEN the output is "A. B.\n1. 2." and the delimiter row is not spoken

#### Scenario: A pipe in prose is not a table

- GIVEN the input "a | b\nc | d" with no delimiter row
- WHEN the pipeline processes it
- THEN the output is unchanged

#### Scenario: Empty cells do not produce empty sentences

- GIVEN the Markdown input "| A | | C |\n|---|---|---|\n| 1 | | 2 |"
- WHEN the pipeline processes it
- THEN the output is "A. C.\n1. 2." with no doubled separators

#### Scenario: Label punctuation before the full stop

- GIVEN the Markdown input "| Метрика: | 5 |\n|---|---|"
- WHEN the pipeline processes it with a profile that expands digits
- THEN the output is "Метрика. пять." with no colon before the stop
