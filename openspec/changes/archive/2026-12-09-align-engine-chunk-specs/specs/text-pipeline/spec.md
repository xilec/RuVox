# Delta: text-pipeline

## MODIFIED Requirements

### Requirement: Engine text profile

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
(the Piper adapter and the `ttsd` sidecar) — and the registry SHALL declare a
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
