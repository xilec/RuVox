# Delta: text-chunking

## ADDED Requirements

### Requirement: Engine-declared synthesis limits

Every engine SHALL declare its per-call limit and its pause policy next to its
text code — in the engine crate's planning module, or in the application
adapter module for an engine without a Rust crate (the `ttsd` sidecar). The
`tts-contract` text profile SHALL NOT carry them: it describes what the engine
reads, not how the engine plans a call. No other module SHALL re-declare an
engine's limit or pause policy; a host that drives an engine without planning
data (the Python sidecar) SHALL pass the declared limit into the call.

The limit SHALL be expressed either in codepoints of normalized text
(`Chars(n)`) or in seconds of produced audio (`Secs(n)`). The pause policy
SHALL declare, in milliseconds, the silence inserted at a paragraph break and
the silence inserted at a language-segment boundary, where `0` means "no
inserted silence".

A `Chars(n)` limit SHALL be passed to the shared splitter directly. A `Secs(n)`
limit SHALL be honored by the engine that declares it, because converting
seconds to a codepoint window needs that engine's duration estimate: the engine
SHALL derive a conservative codepoint budget from a measured chars-per-second
constant, split with the same shared splitter, validate every chunk with its
duration estimator, and re-split a chunk predicted above the engine's hard call
limit at an inner sentence boundary (then a clause boundary, then whitespace,
then a hard split). The shared splitter itself SHALL stay codepoint-based; the
seconds conversion is engine-side behavior, not a second splitter.

#### Scenario: Engines with different limits split by their own numbers

- GIVEN two engines whose planning modules declare `Chars(900)` and
  `Chars(500)`
- WHEN each splits the same long text
- THEN every chunk of the first stays within 900 codepoints and every chunk of
  the second within 500, with no constant shared between them

#### Scenario: The limit comes from the engine's planning data

- GIVEN the engine implementations
- WHEN a chunk limit or a pause is read
- THEN it originates from that engine's planning module, and no other module
  re-declares it

#### Scenario: A second-based limit is data, not behavior yet

- GIVEN the shared codepoint splitter
- WHEN it receives a limit
- THEN a `Secs(n)` limit is still data the splitter does not interpret; the
  engine that declares it converts it into a codepoint budget

#### Scenario: A second-based limit is honored with a measured budget

- GIVEN an engine that declares `Secs(20)`
- WHEN its engine splits a long text
- THEN the engine derives a codepoint budget from its measured
  chars-per-second constant, splits with the shared splitter, and validates
  every chunk with its duration estimator before synthesis

#### Scenario: An over-budget chunk is re-split

- GIVEN a chunk whose predicted duration exceeds the engine's hard call limit
- WHEN the engine validates the split
- THEN the chunk is split at an inner sentence boundary and each part is
  re-validated before it reaches synthesis

## REMOVED Requirements

### Requirement: Profile-declared synthesis limits

**Reason**: The limit and the pause policy no longer live in `TextProfile`.
They describe how the engine plans a synthesis call, not what the pipeline must
rewrite, so the profile stopped carrying them and each engine declares them
next to its text code. Keeping the requirement under its old name would state
the opposite of the implemented behavior.

**Migration**: Read the limit and pause policy from the engine's planning
module (`teratts::profile::CHUNK`, `gigaedge::profile::CHUNK`,
`silero_native::profile::CHUNK`, `src-tauri::tts::piper::profile::CHUNK`,
`src-tauri::tts::silero::profile::CHUNK`) instead of
`TextProfile::chunk`. The values are unchanged; `tts-normalize` passes the
same codepoint limit to the `ttsd` sidecar as before.
