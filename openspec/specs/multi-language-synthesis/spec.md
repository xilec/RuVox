# multi-language-synthesis Specification

## Purpose
TBD - created by archiving change route-latin-spans-to-engines. Update Purpose after archive.
## Requirements
### Requirement: Language segment contract

A mixed-language utterance SHALL be represented as an ordered list of
`Segment`s. Each segment SHALL carry its text, its language, and its codepoint
offset in the normalized utterance. Segments SHALL be derived
from the pipeline's span annotations: an English span becomes an English
segment, and every gap between, before or after spans becomes a Russian
segment. A span without a language (a dictionary override) SHALL stay Russian.
Empty and whitespace-only segments SHALL be skipped without shifting the
offsets of later segments.

Segments SHALL be non-overlapping and SHALL cover the normalized text in
order, so concatenating their text (with the skipped whitespace) reconstructs
the utterance.

#### Scenario: Prose span splits the utterance into three segments

- GIVEN the normalized text `Привет Kubernetes мир` with one English prose span over `Kubernetes`
- WHEN the adapter builds segments
- THEN it produces Russian `Привет ` (offset 0), English `Kubernetes` (offset 7) and Russian ` мир` (offset 17)

#### Scenario: No spans means one Russian segment

- GIVEN a normalized text with no span annotations
- WHEN the adapter builds segments
- THEN it produces exactly one Russian segment covering the whole text

#### Scenario: Dictionary override stays Russian

- GIVEN a dictionary-override span with no language
- WHEN the adapter builds segments
- THEN that range is synthesized by the Russian frontend

### Requirement: Native routing is per engine profile

The pipeline SHALL route a fragment to the engine only when the active
engine's text profile leaves that fragment kind to it: identifiers and fenced
code blocks when the profile marks them `Native`, a Latin run in prose when the
profile declares `reads_latin_natively` and the resolved English reading is
`Native` (see `text-pipeline`). The TeraTTS profile SHALL declare the capability
and route code identifiers and fenced code blocks `Native`; the Piper profile
SHALL route fenced code blocks `Native` while narrating identifiers, and SHALL
declare no native Latin reading, so its prose is narrated whatever the setting
asks. Both Silero profiles — and the `ttsd` sidecar that shares their model
alphabet — SHALL keep narrating every Latin fragment and declare no native
Latin reading. Numbers and units SHALL stay expanded, and URLs and emails SHALL
stay narrated, for every profile including TeraTTS.

A `Native` fragment SHALL NOT be rewritten by a narrating phase, and a
narrated fragment SHALL NOT be handed to the English frontend. A `Native` code
block SHALL reach the adapter with its internal whitespace collapsed to single
spaces and SHALL carry a code-block span with the engine's language, so the
adapter can select the language frontend without guessing from the text.

The code-block routes SHALL apply only in the read narration mode. In brief
mode every profile replaces the block with the announcement and produces no
code-block span.

#### Scenario: TeraTTS reads prose and identifiers natively

- GIVEN the TeraTTS profile and the English reading setting `auto` or `native`
- WHEN the pipeline processes `Kubernetes и getUserData()`
- THEN both Latin fragments stay verbatim and carry English spans

#### Scenario: TeraTTS narrates prose on request but keeps identifiers native

- GIVEN the TeraTTS profile and the English reading setting `narrated`
- WHEN the pipeline processes `Kubernetes и getUserData()`
- THEN `Kubernetes` is transliterated with no English span, while
  `getUserData` stays verbatim with an English identifier span

#### Scenario: TeraTTS reads a code block natively

- GIVEN the TeraTTS profile and the read mode
- WHEN the pipeline processes the fenced block
  `let x = 42; if x == 0 { return; }`
- THEN the code text stays verbatim with an English code-block span, and
  neither the digit nor the operator is read in Russian

#### Scenario: Piper reads code natively but narrates prose

- GIVEN the Piper profile and the read mode
- WHEN the pipeline processes the same text, with the English reading setting
  `native`
- THEN the code block stays verbatim with an English code-block span, while
  `Kubernetes` and `getUserData` are transliterated and carry no English span:
  the engine has no native Latin reading, so the request falls back to
  narration

#### Scenario: Russian-only engines keep narrating

- GIVEN the Silero or Silero Native profile and any English reading setting
- WHEN the pipeline processes the same text
- THEN every Latin fragment and the code block are narrated in Russian and no
  English span is produced

#### Scenario: Structural fragments stay narrated

- GIVEN the TeraTTS profile and the read mode
- WHEN the pipeline processes a URL and an email
- THEN both are narrated in Russian and carry no English span

#### Scenario: Brief mode leaves code to the pipeline

- GIVEN the TeraTTS or the Piper profile and the brief mode
- WHEN the pipeline processes a fenced code block
- THEN the block is replaced with the announcement and no code-block span is
  produced

### Requirement: Segment synthesis and joining

The engine SHALL synthesize each language segment with its own language
frontend and the configured voice, and SHALL concatenate the segment audio
into one 44.1 kHz mono WAV. The voice SHALL NOT change at a language boundary:
TeraTTSv2 voices are cross-lingual, so one selected voice reads both Russian
and English. An isolated Russian segment of at most two letters (a conjunction
or preposition between English fragments) SHALL use a reduced duration scale
(0.3× the configured scale) so the duration predictor does not stretch it to
about a second; longer segments keep the configured scale. A segment with no
alphanumeric character SHALL be skipped, and leading punctuation before a
segment's first word SHALL be trimmed with its codepoint offset accounted for,
so a lone period is never synthesized as a standalone vocalization. Segments
SHALL be separated by the engine's declared segment pause (200 ms for TeraTTS)
and SHALL NOT have a pause appended after the last segment.
Chunking SHALL apply inside a segment, never across segments.

Cancellation SHALL be checked before each segment and before the WAV is
produced; a cancelled call SHALL return a typed cancellation error and SHALL
NOT write a partial file.

#### Scenario: Mixed utterance produces one file

- GIVEN the segments `Привет. ` (Russian), `Kubernetes cluster` (English) and ` готов.` (Russian)
- WHEN the engine synthesizes them
- THEN one WAV contains all three, with 200 ms of silence between them and none after the last

#### Scenario: One voice reads both languages

- GIVEN the configured voice `ru_m5`
- WHEN a mixed utterance is synthesized
- THEN every segment uses the `ru_m5` style tensors, and only the language tag and the Russian accentuation differ

#### Scenario: Leading punctuation is not synthesized

- GIVEN a Russian segment `".\n\nДокументация..."` after an English span
- WHEN the adapter builds segments
- THEN the leading period is trimmed, the segment starts at `Документация`, and no standalone period audio is produced

#### Scenario: One-letter connector is not stretched

- GIVEN the segments `Kubernetes` (English), ` и ` (Russian) and `API` (English)
- WHEN the mixed utterance is synthesized
- THEN the `и` timestamp lasts about 0.28 s instead of the predictor's ~0.9 s

#### Scenario: Cancellation leaves no file

- GIVEN a synthesis cancelled between segments
- WHEN the engine returns
- THEN the error is the typed cancellation and no WAV was written

### Requirement: Unified timestamp timeline

Word timestamps from all segments SHALL be returned as one list in utterance
order. Each timestamp's audio `start`/`end` SHALL be offset by the audio
already produced before its segment; its `start_char`/`end_char` SHALL be
offset by the segment's codepoint start. The list SHALL be sorted,
non-overlapping, and every word SHALL have `start < end`. Timestamps SHALL be
in normalized-text coordinates, so the application maps them through the
existing `char_mapping` to original-document offsets.

#### Scenario: English word keeps its absolute position

- GIVEN a mixed utterance with `Kubernetes` starting at codepoint 14
- WHEN the timestamps are inspected
- THEN the `Kubernetes` timestamp starts after the preceding Russian audio and its character range starts at 14

#### Scenario: Highlight crosses the language boundary

- GIVEN a mixed entry with timestamps from both languages
- WHEN playback moves from a Russian word to the English word
- THEN the active word advances without a gap, overlap or reset

