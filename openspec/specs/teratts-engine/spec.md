# teratts-engine Specification

## Purpose
TBD - created by archiving change add-teratts-engine. Update Purpose after archive.
## Requirements
### Requirement: Model bundle format and verification

The engine SHALL load from a bundle directory containing `manifest.json`,
`unicode_indexer.json`, the four ONNX graphs
(`models/text_encoder.onnx`, `models/duration_predictor.onnx`,
`models/sampler_distilled_cfg3_8step.onnx`, `models/vocoder.onnx`), the voice
styles (`styles/<voice>/style_ttl.npy` and `style_dp.npy`), the RUAccent
dictionary files (`ruaccent/dictionary/accents.json.gz`,
`omographs.json.gz`, `yo_words.json.gz`, `yo_homographs.json.gz`), and the
license files (`LICENSE`, `LICENSE-OPENRAIL`, `RUACCENT_NOTICE.txt`).

`manifest.json` SHALL contain: `format_version`, `bundle_version`, `model_id`,
`model_version`, `upstream_repo`, `upstream_revision`, `opset`, `sample_rate`,
`created_at_utc`, `files[]` with `path`, `asset`, `size` and `sha256` per
file, and `voices[]` with `id` and `language` per voice. `asset` SHALL be the
flat GitHub release asset name, because release assets cannot contain `/`;
`path` SHALL be the bundle-relative location.

Before opening any ONNX session the loader SHALL verify every manifest entry:
the file exists, its size equals `size`, and its sha256 equals `sha256`. A
mismatch MUST fail loading with a typed error naming the file; a corrupt or
partial bundle MUST never reach ONNX Runtime. A `format_version` the loader
does not support MUST fail with a distinct typed error. The loader MUST NOT
download or repair anything.

#### Scenario: Valid bundle loads

- GIVEN a bundle whose files match the manifest sizes and checksums
- WHEN the engine loads it
- THEN the four sessions initialize and the engine reports the manifest
  `model_id` and `bundle_version`

#### Scenario: Corrupted file is rejected

- GIVEN a bundle where `models/vocoder.onnx` does not match its manifest
  sha256
- WHEN the engine loads it
- THEN loading fails with an error naming that file and no session is opened

#### Scenario: Truncated file is rejected without hashing

- GIVEN a bundle where a file's size differs from the manifest
- WHEN the engine loads it
- THEN loading fails before the file is hashed

#### Scenario: Unsupported format version

- GIVEN a manifest with `format_version: 2`
- WHEN the engine loads it
- THEN loading fails with an incompatible-bundle error

#### Scenario: Missing bundle

- GIVEN a directory with no `manifest.json`
- WHEN the engine loads it
- THEN loading fails with a bundle-not-installed error and the availability
  probe reports the engine unavailable

### Requirement: Inference and synthesis parameters

The engine SHALL run the four graphs on the CPU execution provider with the
repository's `ort`/`ort-sys` pins. It SHALL encode text character-by-character
through `unicode_indexer.json` after NFKD, predict the utterance duration with
`duration_predictor`, draw the initial latent `[1, 144, T]` from a seeded
PRNG, run the distilled sampler (8 Euler steps, CFG 3 baked in, `guidance`
passed as 3.0), decode the latent with the causal vocoder in 16-frame chunks
with 20 frames of left context, and trim the waveform to
`round(duration_seconds * 44100)` samples.

`duration_seconds` SHALL be `predictor_output * duration_scale / 1.05`, with
`duration_scale` defaulting to 0.9 (the measured optimum). Intra-op threads
SHALL default to physical-core scale (`available_parallelism / 2`, at least
1) and SHALL be overridable for tests. The seed SHALL be fixed per call, so
the same bundle, text, voice and parameters produce the same WAV on the same
ONNX Runtime build.

#### Scenario: Latent length follows the predicted duration

- GIVEN a text whose predicted duration is `d` seconds
- WHEN the latent is built
- THEN its frame count is `ceil(d * 44100 / 3072)` and the output is trimmed
  to `round(d * 44100)` samples

#### Scenario: Same input and seed reproduce the audio

- GIVEN the same bundle, text, voice and seed
- WHEN the text is synthesized twice
- THEN the two WAV files are identical on the same ONNX Runtime build

#### Scenario: Vocoder chunks match a full decode

- GIVEN a latent of at least 40 frames
- WHEN it is decoded in 16-frame chunks and in one call
- THEN the two waveforms match within a small tolerance and the chunked
  output has no duplicated or missing samples

#### Scenario: Non-positive duration is rejected

- GIVEN a duration predictor output of zero or a negative value
- WHEN synthesis runs
- THEN it fails with a typed synthesis error and writes no WAV

### Requirement: Language tags and text validation

The model requires every fragment to be wrapped in a language tag. The engine
SHALL wrap each language segment in its own top-level tag: `<ru>…</ru>` for
Russian and `<en>…</en>` for English. Tags SHALL be top-level only: nested
tags, an unknown tag name, an unbalanced tag, or a stray `<`/`>` outside a tag
MUST fail with a typed invalid-text error rather than reach the model. The
pipeline SHALL NOT emit tags; wrapping is the engine's job, and a segment's
language is chosen from its span annotation, never guessed from the text.

A native code-block span is the one place where segment text may legitimately
contain the tag delimiters. The engine SHALL replace `<` and `>` inside a
code-block span with spaces before wrapping, because code may contain generics
or comparisons (`Vec<T>`, `a < b`) and the model interprets those characters
only as tag syntax. The codepoint count SHALL stay unchanged so spans, word
timestamps and the `CharMapping` remain valid, and the substitution SHALL be
limited to code-block spans: every other stray `<`/`>` still fails with the
typed error.

#### Scenario: Russian text is wrapped

- GIVEN the normalized text "привет мир"
- WHEN the engine prepares it for synthesis
- THEN the model input is `<ru>привет мир</ru>`

#### Scenario: English segment is wrapped

- GIVEN a segment with language `en` and text "Kubernetes"
- WHEN the engine prepares it for synthesis
- THEN the model input is `<en>Kubernetes</en>`

#### Scenario: Nested tags are rejected

- GIVEN the text `<ru>привет <en>world</en></ru>`
- WHEN the engine validates it
- THEN it fails with a typed invalid-text error

#### Scenario: Stray angle bracket is rejected

- GIVEN a Russian text `привет < мир`
- WHEN the engine validates it
- THEN it fails with a typed invalid-text error

#### Scenario: Angle brackets in native code are neutralised

- GIVEN a normalized text with a code-block span whose text is `Vec<T>`
- WHEN the engine prepares the segments for synthesis
- THEN the English segment reads `Vec T` inside the `<en>` tag, its codepoint
  count is unchanged, and synthesis does not fail

### Requirement: Russian accentuation through RUAccent dictionary mode

The adapter SHALL accentuate Russian segments with the bundled RUAccent
dictionary mode: load the four gzip dictionaries, apply `yo_words` and `accents`
word-by-word to `<ru>` spans, preserve the source casing, and leave a word
unchanged when no entry exists. It SHALL NOT load or call the RUAccent neural
models. A word that already carries an explicit `+` SHALL be left untouched —
the mark is authoritative and MUST NOT be duplicated. Homographs that only the
full neural mode resolves (`замок`) SHALL remain unresolved; this limitation
SHALL be documented. English segments SHALL bypass accentuation entirely: the
English frontend SHALL NOT add or remove stress marks.

Because RUAccent stores one accent per word form, the dictionary cannot
distinguish the genitive of a year («го́да», «1914 года», «с прошлого года»)
from the colloquial plural («года́»). The adapter SHALL correct this one form
after the dictionary step: the word «года» SHALL be accentuated as «г+ода»,
preserving the source casing, regardless of the dictionary entry.

#### Scenario: A dictionary word receives stress

- GIVEN the word "молоко" present in `accents.json.gz`
- WHEN the adapter accentuates it
- THEN the output carries the dictionary's `+` position

#### Scenario: Explicit stress wins

- GIVEN the word "молок+о" with an explicit mark
- WHEN the adapter accentuates the span
- THEN the word is unchanged and carries exactly one `+`

#### Scenario: Unknown word stays untouched

- GIVEN a word absent from every dictionary
- WHEN the adapter accentuates the span
- THEN the word is returned unchanged

#### Scenario: `ё` words are applied

- GIVEN a word present in `yo_words.json.gz`
- WHEN the adapter accentuates the span
- THEN the word is returned in its `ё` spelling with the dictionary stress

#### Scenario: English segment is not accentuated

- GIVEN an English segment "Kubernetes cluster"
- WHEN the adapter prepares it
- THEN the text is unchanged and contains no `+` marks

#### Scenario: The year genitive «года» is stressed on the o

- GIVEN `accents.json.gz` carries «года» → «год+а» (the colloquial plural)
- WHEN the adapter accentuates the word "года"
- THEN the output is «г+ода», not the dictionary's «год+а»

### Requirement: Unsupported-codepoint gate

The adapter SHALL normalize text to NFKD and drop every codepoint absent from
`unicode_indexer.json`, emitting one counted `tracing::warn` that lists the
dropped codepoints and their count. The gate SHALL NOT fail synthesis for
ordinary punctuation. A digit that survives the pipeline SHALL be treated as
a normalization gap: it is dropped by the same gate and the warning SHALL name
it explicitly, because the model cannot read digits and the pipeline owns
number expansion.

#### Scenario: Unsupported punctuation is dropped with a warning

- GIVEN a text containing an em dash absent from the indexer
- WHEN the adapter prepares the text
- THEN the dash is removed, the rest is unchanged, and one warning names it

#### Scenario: Supported text passes unchanged

- GIVEN Russian letters, digits-free punctuation and spaces present in the
  indexer
- WHEN the adapter prepares the text
- THEN no codepoint is dropped and no warning is emitted

#### Scenario: A surviving digit is reported as a normalization gap

- GIVEN a text that still contains the digit `5` after normalization
- WHEN the adapter prepares the text
- THEN the digit is dropped and the warning names it as a normalization gap

### Requirement: No double normalization

The adapter SHALL NOT expand numbers, transliterate Latin text, substitute
symbols or units, or run `num2words`. Those decisions belong to the pipeline
and are declared by the text profile (`digits: Expanded`, `units: Expanded`,
and the per-kind fragment routes, which may be `Native`). The only text
transformations the adapter performs are tag wrapping, neutralising tag
delimiters inside a native code-block span, RUAccent dictionary accentuation,
NFKD and the codepoint gate.

#### Scenario: Expanded numbers are not expanded again

- GIVEN the pipeline output "двадцать пять процентов"
- WHEN the adapter prepares it
- THEN the text still reads "двадцать пять процентов" and contains no digits

#### Scenario: Transliterated Latin is not transliterated again

- GIVEN the pipeline output "эй пи ай"
- WHEN the adapter prepares it
- THEN the text is unchanged apart from tags and stress marks

#### Scenario: Native Latin is not transliterated

- GIVEN the pipeline output "Kubernetes" in an English segment
- WHEN the adapter prepares it
- THEN the text is unchanged apart from tags and stress marks

### Requirement: Chunking under the seconds limit

The engine SHALL honor the `Limit::Secs(20)` it declares in
`teratts::profile::CHUNK` by deriving a conservative codepoint budget from a
measured chars-per-second constant, splitting with the shared splitter, and
validating every chunk with the duration predictor. A chunk predicted above the
model's hard 25-second call limit SHALL be re-split at the last sentence
boundary inside it (then a clause boundary, then whitespace, then a hard split)
and re-validated. The engine SHALL insert the paragraph pause it declares
(250 ms) after a chunk that ended at a paragraph break and the segment pause
(40 ms) between chunks, and SHALL check cancellation before dispatching each
chunk to a lane. A cancellation raised while chunks are running SHALL discard
their audio and still return the cancellation error.

#### Scenario: A long article is split into bounded chunks

- GIVEN a multi-paragraph text whose single-call duration would exceed 25 s
- WHEN it is synthesized
- THEN every chunk is predicted at or below 25 s and the chunks cover the text
  in order without dropping content

#### Scenario: An over-budget chunk is re-split

- GIVEN one sentence whose predicted duration exceeds 25 s
- WHEN the chunker validates it
- THEN it is split at an inner boundary and each part is re-validated

#### Scenario: Pauses are inserted between chunks

- GIVEN two consecutive chunks without a paragraph break
- WHEN their audio is joined
- THEN 40 ms of silence separates them; after a paragraph break the pause is
  250 ms

#### Scenario: Cancellation stops between chunks

- GIVEN a synthesis in progress with several chunks
- WHEN cancellation is requested after the first chunk
- THEN synthesis stops with a cancellation error, chunks that had not been
  dispatched are not synthesized, and no output WAV is written

### Requirement: Approximate word timestamps

The engine SHALL return word timestamps with exact sentence boundaries and
approximate word boundaries: each chunk is sentence-bounded, so its audio
range is exact; inside a chunk, the duration predictor is run on cumulative
word prefixes, the predicted boundaries are scaled to the actual chunk
duration, and the timeline is shifted past leading silence. The predictor's
cumulative values SHALL be converted to non-negative per-word durations, and
every word SHALL receive a minimum share of the chunk so no interval collapses
to zero length. Timestamps SHALL be sorted, monotonic, non-overlapping, with
`start < end` for every word, and their last `end` SHALL be at most the audio
duration. Word ranges SHALL be in normalized-text coordinates so the
application can map them to the original document through `char_mapping`. For a
mixed-language utterance, segment offsets SHALL be applied so the list remains
one utterance-wide timeline. The approximation SHALL be documented: pauses are
attributed to the preceding word, so word boundaries may lag an ASR reference
by 0.2–0.4 s.

Alignment SHALL work on the words that are actually spoken. A source token made
only of characters the alphabet gate dropped is filtered out of the source list,
and a prepared token made only of `+` is filtered out of the prepared list: a `+`
without a vowel is a stress mark that belongs to no word, while every `+` is
stripped from the source words. A word-count mismatch that these two filters do
not explain SHALL NOT fail the chunk: the chunk SHALL keep its audio, return an
empty word list for that chunk only (so the sentence gets no highlight), and the
engine SHALL log a warning naming both counts. The audio of a chunk SHALL NOT
depend on the timestamp estimate.

#### Scenario: Sentence boundaries are exact

- GIVEN a two-sentence text synthesized as two chunks
- WHEN the timestamps are inspected
- THEN the first sentence's words all end before the second sentence's first
  word starts, at the chunk boundary

#### Scenario: Timestamps are monotonic and inside the audio

- GIVEN any synthesized text
- WHEN the timestamps are inspected
- THEN `start < end` for every word, each `start` is at least the previous
  `end`, and the last `end` does not exceed the duration

#### Scenario: Prefix prediction keeps punctuation

- GIVEN a sentence with commas and a colon
- WHEN its word prefixes are measured
- THEN every prefix preserves the punctuation of the sentence prefix

#### Scenario: Mixed-language segments share one timeline

- GIVEN Russian, English and Russian segments synthesized in order
- WHEN the timestamps are inspected
- THEN each segment's words are offset by the audio and codepoint position
  already produced, and the whole list stays monotonic with `start < end`

#### Scenario: A standalone stress mark keeps the chunk's timeline

- GIVEN a chunk whose text carries a literal `+` between words ("рес едит +
  аппли едит")
- WHEN its timestamps are estimated
- THEN the mark is neither counted nor highlighted, and the words of the chunk
  keep their timeline

#### Scenario: An unexplained mismatch degrades instead of failing

- GIVEN a chunk whose prepared word count still differs from the source after
  both filters
- WHEN its timestamps are estimated
- THEN the chunk returns an empty word list, the synthesis succeeds, and a
  warning names both counts

### Requirement: Voices and defaults

The voice catalogue SHALL come from the manifest `voices[]` and the
`styles/<voice>/` directories. The voices SHALL be `ru_m5` (default), `ru_f1`,
`ru_f2`, `ru_m1`, `eng_f5`, `eng_m3`, `eng_f3`, `eng_m4`, `eng_f4_whisper`
and `eng_m2_whisper`. Every voice SHALL be usable for both languages: a
segment's language selects the tag and whether RUAccent runs, never the voice.
Selecting a different voice SHALL NOT reload the ONNX graphs. An unknown voice
MUST fail with a typed `voice_unknown` error listing the available voices.

#### Scenario: The default voice is ru_m5

- GIVEN no `teratts_voice` in the config
- WHEN a synthesis runs
- THEN the `ru_m5` style tensors are used

#### Scenario: Unknown voice is rejected

- GIVEN the voice id `ru_m9`
- WHEN synthesis is requested
- THEN it fails with `voice_unknown` and the message lists the available voices

#### Scenario: The selected voice reads an English segment

- GIVEN the configured voice `ru_m5`
- WHEN an English segment is synthesized
- THEN the `ru_m5` style tensors are used, not an English voice

#### Scenario: A voice change keeps the graphs loaded

- GIVEN a loaded engine
- WHEN the next synthesis uses a different voice
- THEN no ONNX session is re-created

### Requirement: Typed errors

The engine SHALL report failures as typed errors with stable machine-readable
codes and Russian user-facing messages: `bundle_not_installed`,
`bundle_corrupt`, `bundle_incompatible`, `voice_unknown`, `text_invalid_tags`,
`synthesis_failed` and `teratts_cancelled`. ONNX Runtime failures SHALL be
mapped to `synthesis_failed` with the underlying message; no panic SHALL cross
the engine boundary.

#### Scenario: Each failure carries its code

- GIVEN each of the failure conditions above
- WHEN the engine reports it
- THEN the error carries the matching code and a Russian message

### Requirement: Licensing and attribution

The bundle SHALL ship `LICENSE`, `LICENSE-OPENRAIL` and
`RUACCENT_NOTICE.txt`. The repository SHALL ship `teratts/NOTICE` identifying
the upstream model, the fine-tuning provenance, the modifications made for the
bundle, and the use-based restrictions. `README.md` and `README.en.md` SHALL
carry the commercial attribution "Text-to-speech powered by TeraTTSv2 by
TeraSpace" with a link, and an accurate license section: Silero Native stays
non-commercial, TeraTTSv2 — the default engine — is the commercially usable
option under OpenRAIL-M with its attribution condition, and RUAccent stays MIT
with its notice.

#### Scenario: License files are present in the bundle

- GIVEN a downloaded bundle
- WHEN its root is listed
- THEN `LICENSE`, `LICENSE-OPENRAIL` and `RUACCENT_NOTICE.txt` exist

#### Scenario: Attribution is present in both READMEs

- GIVEN `README.md` and `README.en.md`
- WHEN the attribution string is searched
- THEN both contain it with a link to the TeraSpace model

### Requirement: Parallel chunk synthesis across lanes

The engine SHALL synthesize the chunks of one utterance concurrently across a
pool of independent ONNX session sets ("lanes"), at most one chunk per lane at
a time. The pool SHALL default to four lanes — or fewer when the machine's
thread budget cannot give every lane at least one intra-op thread — and the
engine's intra-op thread budget (half the logical cores, as before) SHALL be
split evenly across the lanes, never below one thread per lane. Every chunk
SHALL be planned before any lane starts: split under the seconds limit,
validated by the duration predictor, and assigned its segment's language and
synthesis options. Planned chunks SHALL be assembled strictly in text order;
lane scheduling MUST NOT change the produced samples, the pause placement or
the timestamps. An engine loaded with `n` lanes and `t` intra-op threads per
lane SHALL therefore produce the same WAV bytes and timestamps as an engine
loaded with one lane and the same `t` threads.

The streaming path SHALL return the same word timestamps as the buffered path
when the caller asks for them: the same `run_plan` closure computes them, and
the streamed words SHALL use one ordered timeline in whole-utterance codepoint
coordinates, offset by each chunk's audio start and `text_start`. A caller that
does not ask for timestamps SHALL NOT pay for the duration predictor.

#### Scenario: The default pool splits the thread budget

- GIVEN a thread budget of 12 intra-op threads
- WHEN the default pool is derived from it
- THEN it has 4 lanes with 3 threads each; a budget of 3 threads yields 3 lanes
  with one thread each, and a budget of 1 thread yields a single lane

#### Scenario: Lane count does not change the audio

- GIVEN a multi-chunk text synthesized by an engine with one lane and by an
  engine with four lanes, both at one intra-op thread
- WHEN their outputs are compared
- THEN the WAV samples, the pause lengths and the timestamps are identical

#### Scenario: Buffered and streamed output stay identical on a lane pool

- GIVEN an engine loaded with the default pool
- WHEN the same text is synthesized through the buffered and the streaming
  paths
- THEN both emit the same samples in the same order, with the same pause parts
  and part offsets

#### Scenario: Streamed timestamps match the buffered ones

- GIVEN an engine loaded with the default pool and a text with several chunks
- WHEN the text is synthesized through the buffered path and through the
  streaming path with a timestamp collector
- THEN both produce the same word list: same words, same start/end times and
  the same codepoint ranges

#### Scenario: Timestamps keep one ordered timeline across lanes

- GIVEN a mixed-language utterance whose chunks complete out of order
- WHEN the timestamps are inspected
- THEN they are sorted, monotonic, non-overlapping, and each word's range stays
  inside its chunk's audio range

### Requirement: Neural accentuation through the optional RUAccent component

The TeraTTS text frontend SHALL accentuate Russian text with the neural RUAccent
pipeline when the optional `ruaccent-nn` component is installed. The pipeline
SHALL run on the normalized text before chunking, in sentence windows of at most
512 subword tokens, so context-dependent homographs are resolved from the
surrounding sentence. It SHALL mark stress with the `+` notation the engine
already consumes.

The pipeline SHALL consist of the stress-usage classifier, the ё-homograph
resolver, the omograph resolver and the character-level accent model, with the
Hugging Face tokenizers that ship next to them.

Explicit `+` marks from the text or the user dictionary SHALL remain
authoritative and SHALL NOT be re-accented.

If the component is missing or fails to load, the frontend SHALL fall back to the
dictionary mode and log a warning; a missing or broken accent component SHALL NOT
fail synthesis.

#### Scenario: Context-dependent year forms

- GIVEN the `ruaccent-nn` component is installed
- WHEN «В 1914 году город был столицей» and «До 1914 года это был посёлок» are
  synthesized
- THEN «году» carries the locative stress («год+у») instead of the dictionary's
  dative «г+оду»
- AND «года» carries the genitive stress («г+ода») instead of the dictionary's
  «год+а»

#### Scenario: Homographs resolved from context

- GIVEN the neural pipeline is active
- WHEN «На двери висит замок» and «Старый замок стоял на горе» are synthesized
- THEN the first «замок» is stressed «зам+ок» and the second «з+амок»

#### Scenario: Function words stay unmarked

- GIVEN the neural pipeline is active
- WHEN a sentence starts with a preposition or a particle
- THEN the function word carries no `+` mark, unlike the dictionary mode

#### Scenario: Fallback without the component

- GIVEN the component is not installed
- WHEN a text is synthesized
- THEN the dictionary mode accents the text as before
- AND synthesis succeeds

#### Scenario: Broken component falls back

- GIVEN the component directory exists but a model file is corrupt
- WHEN synthesis starts
- THEN the engine logs a warning, uses the dictionary mode and completes
  synthesis

### Requirement: Streamed part plan position

The streaming path SHALL expose the position of every emitted `AudioPart` in the
utterance's chunk plan: `chunk_index` — zero-based, `None` for a pause part —
and `chunk_total`, the number of planned chunks with pauses excluded, constant
for every part of one stream. Together they let a consumer derive how many
chunks are done and how many remain without knowing the plan itself.

#### Scenario: Chunk parts report consecutive indexes and one plan size

- GIVEN a text that the chunk budget splits into several chunks
- WHEN it is synthesized through the streaming path
- THEN every chunk part carries a `chunk_index` starting at 0 and increasing by
  one, every part carries the same non-zero `chunk_total`, and pause parts carry
  no `chunk_index`

### Requirement: Shared streaming contract

The engine SHALL implement `tts_engine::StreamingEngine`. Loading SHALL go
through the same verified bundle path as the inherent constructor and report a
missing, corrupt or incompatible bundle as the shared typed error variants.

The contract accessors SHALL report the engine identity `terattsv2-distilled`,
the fixed 44 100 Hz output rate, the bundle voices in bundle order, the engine
text profile `teratts::profile::PROFILE`, and the 250 ms paragraph pause
declared in `teratts::profile::CHUNK.pauses`.

The engine SHALL own the text plan for a contract call, using the same
`teratts::plan` decisions the application adapter uses: spans are sorted,
non-overlapping codepoint ranges, a span with language `en` becomes an English
segment, every other span stays Russian, punctuation-only gaps are dropped or
merged into a neighbouring run, and `<`/`>` inside a `CodeBlock` span become
spaces with the codepoint count unchanged. Unknown span kinds SHALL be ignored.

`synthesize` SHALL validate the voice first (an unknown id returns
`VoiceUnknown` with the available ids), then the text (empty, whitespace-only or
wordless text returns `InvalidText`); nothing SHALL reach the sink before both
checks pass. It SHALL then drive the existing streaming synthesis and emit each
ready part through the sink, with silence between chunks and segments emitted
as zero samples. The cancellation token SHALL be polled before the first emit
and after every sink call; after cancellation no further sink call SHALL
happen, the call SHALL return `Error::Cancelled`, and the instance SHALL stay
usable. `Summary::samples` SHALL equal the total samples emitted, and
`Summary::sample_rate` SHALL equal `sample_rate()`.

#### Scenario: Identity and rate come from the bundle

- GIVEN a loaded bundle with the default voice catalogue
- WHEN the contract accessors are read
- THEN `engine_id()` is `terattsv2-distilled`, `sample_rate()` is 44 100 Hz,
  `voices()` lists the bundle voices, and `paragraph_pause()` is 250 ms

#### Scenario: The engine plans mixed-language segments

- GIVEN the text "Привет, world и снова мир." with an English span over `world`
- WHEN it is synthesized through the contract
- THEN the call returns audio whose sample count matches `Summary::samples`,
  and the planning produces Russian, English and Russian segments in order
  with whole-text codepoint offsets

#### Scenario: Code markup is neutralized without shifting

- GIVEN a text with a `CodeBlock` span containing `Vec<T>` and a stray `<`
  outside any span
- WHEN it is synthesized through the contract
- THEN the code span is planned with spaces instead of the delimiters, the
  codepoint count is unchanged, and the stray delimiter fails validation

#### Scenario: Audio arrives progressively

- GIVEN a text of about ten engine chunks
- WHEN it is synthesized through the contract
- THEN the sink is called at least three times and the first call carries less
  than a third of the total samples

#### Scenario: Cancellation from the sink stops the stream

- GIVEN a sink that cancels the token during its first call
- WHEN the engine reaches the next part
- THEN no further sink call happens, the call returns `Error::Cancelled`, and a
  following synthesis on the same instance produces audio

#### Scenario: Validation happens before audio

- GIVEN an empty text and an unknown voice
- WHEN the request is validated
- THEN `VoiceUnknown` wins over `InvalidText` and no sink call happens
- AND wordless text with a known voice returns `InvalidText` with no sink call

### Requirement: Timed synthesis path

TeraTTSv2 SHALL implement `tts_engine::TimedEngine` by routing the timed call
through the same planner, chunk loop and duration predictor that back
`synthesize_stream_with_timestamps`. `TimedWord` ranges SHALL stay in
whole-utterance normalized-text codepoint coordinates; `word` SHALL be the
source word without stress hints. The timed path SHALL NOT re-plan the text or
recompute timestamps in the application adapter.

Chunk boundaries known to the engine SHALL be reported through the progress
callback as `(index + 1, chunk_total)`, in the same order as the audio parts
are emitted. Validation order and cancellation checks SHALL match the
`StreamingEngine` path.

#### Scenario: Timed words match the buffered timeline

- GIVEN a normalized text with several chunks and a loaded bundle
- WHEN it is synthesized through the timed contract and through the inherent
  buffered API
- THEN both return the same word strings, times and codepoint ranges in order

#### Scenario: Markup and stress hints keep their coordinates

- GIVEN a code span containing `<` and `>` and a user dictionary `+` mark
- WHEN `synthesize_timed` returns its words
- THEN every range still points at the corresponding codepoint of the input
  text and no `+` appears in a word string

#### Scenario: Progress follows planned chunks

- GIVEN a text the planner splits into N chunks
- WHEN the timed call runs to completion
- THEN progress is reported once per finished chunk with `total == N`,
  starting at `(0, N)` and ending at `(N, N)`

### Requirement: Model rate is authoritative without Piper comparison
The TeraTTSv2 adapter SHALL take its sample rate from the bundle manifest. Its requirements SHALL NOT refer to Piper as a comparison engine.

#### Scenario: manifest rate is used
- **WHEN** TeraTTSv2 loads a bundle with a declared sample rate
- **THEN** that rate is used without consulting a Piper profile or configuration field

### Requirement: Synthesis output contract and model identity (Piper retired)
`TtsEngine::synthesize` SHALL write a mono 44 100 Hz PCM16 WAV to `out_wav`
and return `duration_sec` equal to the actual audio duration. The shared
ignores it; the Opus encoder resamples 44.1 → 48 kHz on its existing off-list
path. `model_info` SHALL return the manifest `model_id` with the
`bundle_version` and the sha256 of `manifest.json` (a small file, safe to hash
at load time).

#### Scenario: WAV properties match the model

- GIVEN a successful synthesis
- WHEN the output file is inspected
- THEN it is mono, PCM16, 44 100 Hz, and its duration equals the returned
  `duration_sec` within one sample

#### Scenario: The configured sample rate does not change the file

- GIVEN `sample_rate: 24000` in the config
- WHEN TeraTTS synthesizes
- THEN the WAV is still 44 100 Hz

#### Scenario: Model identity is reported

- GIVEN a loaded bundle with `model_id: "terattsv2-distilled"` and
  `bundle_version: 1`
- WHEN `model_info` is queried
- THEN the name contains both values and the sha256 is the manifest's

