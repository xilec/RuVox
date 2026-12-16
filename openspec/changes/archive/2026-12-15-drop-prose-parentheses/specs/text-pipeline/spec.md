## ADDED Requirements

### Requirement: Prose parentheses follow the engine profile

The pipeline SHALL drop prose parentheses as a word boundary when the active
profile declares `parentheses: Drop`. A dropped parenthesis SHALL leave one
space when it sat between two non-whitespace characters and SHALL NOT leave a
duplicate space next to existing whitespace, so `текст(примечание)ещё` reads
«текст примечание ещё» instead of gluing words. Parentheses SHALL NOT be
narrated as words in prose; code narration keeps its own «открывающая скобка» /
«закрывающая скобка» readings. With `parentheses: Keep`, the pipeline SHALL
leave `(` and `)` unchanged. Parentheses consumed by URLs, numeric spans, inline
code and native code blocks SHALL keep the reading their own phase gives them.

#### Scenario: Silero drops prose parentheses

- GIVEN the Silero profile declares `parentheses: Drop`
- WHEN the pipeline processes "Вызови getUserData() через API"
- THEN the output is "Вызови гет юзер дата через эй пи ай"

#### Scenario: Adjacent dropped parentheses keep the word boundary

- GIVEN the Silero profile declares `parentheses: Drop`
- WHEN the pipeline processes "текст(примечание)ещё"
- THEN the output is "текст примечание ещё"

#### Scenario: A Keep profile preserves parentheses

- GIVEN the GigaEdge profile declares `parentheses: Keep`
- WHEN the pipeline processes "Вызови getUserData() через API"
- THEN the output is "Вызови гет юзер дата() через эй пи ай"

## MODIFIED Requirements

### Requirement: Engine text profile (Piper retired)

The system SHALL describe what each engine can read in a data-only text
profile containing: the language codes the engine accepts natively; whether the
engine reads Latin prose natively (`reads_latin_natively`); the fragment route
for identifiers and fenced code blocks (see the next requirement); whether the
engine reads digits natively; whether it reads units natively; its stress
support (`None`, `Auto`, `Manual`); its handling of prose parentheses (`Keep`
or `Drop`); and the codepoints it accepts (`Any` or an explicit alphabet).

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

### Requirement: Pipeline entry points and integration

The system SHALL normalize all text through `TTSPipeline` before TTS
synthesis. `TTSPipeline::process_for_engine(input, &profile)` SHALL be the
primary entry point and SHALL return the normalized text, its `CharMapping` and
its span annotations. `TTSPipeline::process_with_char_mapping(input)` SHALL
remain as a compatibility wrapper equivalent to
`process_for_engine(input, REFERENCE_PROFILE)`, returning text and mapping
only, where the reference profile is the Silero one. The system SHALL NOT
expose a bare `process(input)` that discards the mapping.

The pipeline SHALL be shared as `Arc<Mutex<TTSPipeline>>` in `AppState` and
invoked from the `add_text_entry` / `add_clipboard_entry` commands
(normalization before synthesis) and from `preview_normalize` (normalization
preview dialog). Both call sites SHALL read the profile from the active engine
in the same lock-free read that supplies the code-block narration mode and the
voice, so the text is normalized for the engine the caller saw. A later switch
between normalization and synthesis is fixed by the generation snapshot, not
by holding the pipeline lock, which no longer spans both steps. The preview
SHALL therefore show the text the engine seen by the dialog will speak.

When normalization yields an empty string, the system SHALL reject synthesis
with the user-visible error "нормализация вернула пустой текст".

#### Scenario: Normalization before synthesis

- GIVEN the user adds the text "Вызови getUserData() через API"
- WHEN `add_text_entry` runs the normalization phase with the reference profile
- THEN the pipeline produces "Вызови гет юзер дата через эй пи ай"
  (parentheses are dropped as a word boundary; only the identifier and the
  English word are normalized) and synthesis proceeds with the normalized text

#### Scenario: A Keep profile leaves parentheses in the normalized text

- GIVEN the GigaEdge profile
- WHEN the pipeline processes "Вызови getUserData() через API"
- THEN the pipeline produces "Вызови гет юзер дата() через эй пи ай"

#### Scenario: Empty input

- GIVEN an empty input string
- WHEN `process_for_engine` is called
- THEN the system returns an empty string, an empty `CharMapping` and no spans,
  without running any phase

#### Scenario: Whitespace-only input rejected

- GIVEN input that contains only whitespace
- WHEN the pipeline processes it
- THEN the normalized result is empty and the synthesis command fails with
  "нормализация вернула пустой текст"

#### Scenario: process and process_with_char_mapping are consistent

- GIVEN any input text
- WHEN both `process_for_engine(input, REFERENCE_PROFILE)` and
  `process_with_char_mapping(input)` are called on it
- THEN both return the same text and the same `CharMapping`

#### Scenario: Preview follows the active engine

- GIVEN the active engine's profile routes prose Latin runs `Native`
- WHEN `preview_normalize` runs
- THEN the previewed text keeps the Latin run instead of transliterating it
