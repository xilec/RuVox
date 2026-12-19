# gigaedge-engine Specification

## Purpose
TBD - created by archiving change add-gigaedge-engine. Update Purpose after archive.
## Requirements
### Requirement: Model bundle format and verification

The engine SHALL load from a bundle directory containing `manifest.json`, the
acoustic models (`models/bert.onnx`, `models/text_qf0.onnx`,
`models/full_text.onnx`, `models/length_regulator.onnx`, `models/flow.onnx`,
`models/decoder.onnx`, `models/pause_predictor.onnx` (optional — a bundle
without it keeps the text pauses) and their `.onnx.data` weight files where the
graph has one), `models/bert_vocab.txt`,
`models/voice.json`, `models/question_rules.json`, and the Russian
pronunciation data under `text/ru/` (`stress.dict`, `stress.onnx`,
`stress_vocab.txt`, `yo.dict`, `yo_extra.tsv`, `homographs.tsv`,
`homographs_priors.tsv`, `stress_overrides.tsv`, `hyphen.tsv`,
`no_pause_words.txt`, `e_to_eh.tsv`), plus the license files.

`manifest.json` SHALL contain `format_version`, `bundle_version`, `model_id`,
`model_version`, `upstream_repo`, `upstream_revision`, `opset`, `sample_rate`,
`created_at_utc`, `files[]` with `path`, `asset`, `size` and `sha256` per file,
and `voices[]` with `id` and `speaker` per voice.

Before opening any ONNX session the loader SHALL verify every manifest entry:
the file exists, its size equals `size`, and its sha256 equals `sha256`. A
mismatch MUST fail loading with a typed error naming the file; a corrupt or
partial bundle MUST never reach ONNX Runtime. A `format_version` the loader
does not support MUST fail with a distinct typed error before any file is
hashed. The loader MUST NOT download or repair anything.

#### Scenario: Valid bundle loads

- GIVEN a bundle whose files match the manifest sizes and checksums
- WHEN the engine loads it
- THEN the seven sessions initialize and the engine reports the manifest
  `model_id`, `bundle_version` and `upstream_revision`

#### Scenario: Corrupted file is rejected

- GIVEN a bundle where `models/decoder.onnx` does not match its manifest sha256
- WHEN the engine loads it
- THEN loading fails with an error naming that file and no session is opened

#### Scenario: Truncated file is rejected without hashing

- GIVEN a bundle where a file's size differs from the manifest
- WHEN the engine loads it
- THEN loading fails before the file is hashed

#### Scenario: Unsupported format version

- GIVEN a manifest with `format_version: 2`
- WHEN the engine loads it
- THEN loading fails with an incompatible-bundle error and no file is hashed

#### Scenario: Missing bundle

- GIVEN a directory with no `manifest.json`
- WHEN the engine loads it
- THEN loading fails with a bundle-not-installed error and the availability
  probe reports the engine unavailable

### Requirement: Inference pipeline and parameters

The engine SHALL run every graph on the CPU execution provider with the
repository's `ort`/`ort-sys` pins, with intra-op threads sized from the host's
physical parallelism and at least one thread. It SHALL tokenize the plain text
with `bert_vocab.txt` wordpieces, run `bert.onnx`, encode the marked text into
`text_ids` over the voice alphabet with blank interspersion, derive the
prosody labels from the voice configuration and the question rules, and run
`text_qf0`, `full_text`, `length_regulator`, `flow` and `decoder` with the
streaming `prev_outputs` state passed from window to window. When
`pause_predictor.onnx` is present it SHALL add pauses where the model scores
above the voice's `pause_threshold`; without the file pauses come from the
text only.

Inference parameters SHALL come from `voice.json`: `blank_intersperse`,
`length_scale`, `gain_db`, the streaming windows (`num_frames`,
`flow_overlap`, `decoder_overlap`) and `model_sample_rate`. The
`noise_scale` and `noise_scale_w` values SHALL be fixed at 0.0 so the same
paragraph produces the same audio. Output gain SHALL follow the voice
reference level; the engine's own `speed` SHALL stay 1.0. The engine SHALL reject at load a voice
whose speaker is negative or beyond `n_speakers`.

#### Scenario: WAV header and rate

- GIVEN a loaded engine and any Russian text
- WHEN synthesis returns
- THEN the WAV is 24 000 Hz mono PCM16 and its sample count matches the
  reported duration

#### Scenario: Unknown voice is rejected

- GIVEN an engine loaded with voices `voice_1` and `voice_2`
- WHEN the adapter requests `voice_3`
- THEN synthesis fails with a `voice_unknown` error and writes no WAV

#### Scenario: Speaker outside the table fails at load

- GIVEN a manifest mapping `voice_1` to speaker `2` and a `voice.json` with
  `n_speakers: 2`
- WHEN the engine loads
- THEN loading fails naming the voice and the session is not opened

#### Scenario: Missing pause model keeps the text pauses

- GIVEN a bundle without `models/pause_predictor.onnx`
- WHEN the text has no pause marks
- THEN synthesis succeeds and inserts only the paragraph-chunk and punctuation pauses

### Requirement: Text preparation from normalized input

The engine SHALL treat its input as text the RuVox pipeline has already
normalized: Russian words with punctuation, digits and units already expanded,
Latin already transliterated. It MUST NOT expand numbers, units, dates or
abbreviations, and MUST NOT transliterate Latin; those constructs are the
pipeline's responsibility and a second normalizer would rewrite them twice.

The preparation SHALL, in order:

1. lower-case the text and map the punctuation RuVox emits to the engine
   alphabet (`—`/`–` to `-`, `«»`/„“” to `"`, `…` to `.`), keeping `+` stress
   marks and recording a codepoint map back to the input;
2. drop codepoints the voice alphabet does not contain, replacing a separator
   with a space, and report the dropped set in one `tracing::warn`;
3. split the normalized text into paragraphs at blank lines; a paragraph of
   at most 700 code points and 650 marked symbols is one acoustic chunk, and a
   longer paragraph is cut at a sentence boundary, then at a word boundary,
   then at the 700-code-point and 650-marked-symbol budgets, so every chunk
   stays below the 800 marked symbols of the acoustic model; the engine inserts
   the 500 ms paragraph pause after a chunk;
4. stress every word that has a vowel through the ported `Stresser` in its
   documented order — explicit `+` from the user dictionary, hyphenated
   words, ё, homograph rules and priors, overrides, one-vowel words, the
   stress dictionary, the unknown-word stress model — with the explicit mark
   always winning;
5. build the plain spelling for BERT (no stress marks, ё kept as written) and
   the marked spelling for the acoustic model (upper-case stressed vowels and
   ё, `^` pauses, no space before `.,;:?!-` and `)`, no space after `(`), with
   the word ranges in both.

#### Scenario: Two sentences get a pause between them

- GIVEN the normalized text "Привет, мир.\n\nКак дела?"
- WHEN the engine prepares it
- THEN the first paragraph chunk ends with `.`, the second with `?`, and a
  500 ms paragraph pause is emitted between the two audio segments

#### Scenario: A long paragraph is cut below the acoustic limit

- GIVEN a normalized paragraph longer than 700 code points or 650 marked symbols
- WHEN the engine prepares it
- THEN it is split into chunks of at most 700 code points and 650 marked
  symbols at sentence or word boundaries, no chunk crosses the paragraph, and
  synthesis does not fail with a model-limit error

#### Scenario: A Windows line break is not a paragraph break

- GIVEN the text "а\r\nб" or "а\r\n\r\nб"
- WHEN the engine prepares it
- THEN one CRLF pair is one newline, so the first text is one chunk and only
  the second gets a paragraph pause

#### Scenario: Explicit stress wins over the dictionary

- GIVEN the normalized text contains "молок+о"
- WHEN the preparation stresses the sentence
- THEN the marked word carries a single upper-case `О` and no other stress
  mark is added to it

#### Scenario: A dictionary word receives stress

- GIVEN a word present in `stress.dict` and written without a `+`
- WHEN the preparation stresses the sentence
- THEN the marked word carries exactly one upper-case stressed vowel

#### Scenario: ё is restored

- GIVEN a word present in `yo.dict` and written with `е`
- WHEN the preparation stresses the sentence
- THEN the plain spelling keeps the written `е` and the marked spelling carries
  an upper-case `Ё`

#### Scenario: Homograph rule chooses a reading

- GIVEN a homograph with a rule in `homographs.tsv` that matches its neighbours
  and a default reading that does not
- WHEN the preparation stresses the sentence
- THEN the marked word uses the rule's reading

#### Scenario: Unsupported characters are dropped and counted

- GIVEN normalized text containing `«` and `№`
- WHEN the engine prepares it
- THEN the symbols do not reach the acoustic model and one warning lists them

#### Scenario: A digit never reaches the model

- GIVEN normalized text that still contains a digit (a pipeline gap)
- WHEN the engine prepares it
- THEN the digit is dropped and reported, and synthesis does not fail

### Requirement: Voices, sample rate and output contract

The engine SHALL expose the voices of the installed bundle manifest, in
manifest order, each mapped to its speaker row. The configuration default SHALL
be `voice_2` when the config carries no choice; an unknown voice MUST fail with
`voice_unknown`. The engine SHALL always produce 24 kHz mono PCM16 WAV and
ignore the requested sample rate, reporting the produced duration; the player
and the Opus encoder handle resampling. Speed control stays outside the engine.

#### Scenario: Voice catalogue follows the manifest

- GIVEN a bundle whose manifest lists `voice_1` and `voice_2`
- WHEN the application asks for the catalogue
- THEN it receives both ids in manifest order

#### Scenario: Requested sample rate does not change the file

- GIVEN a host config with `sample_rate: 48000`
- WHEN the engine synthesizes
- THEN the WAV header still says 24 000 Hz and the duration matches the samples

#### Scenario: Duration matches the produced audio

- GIVEN any successful synthesis
- WHEN it returns
- THEN the reported `duration_sec` equals the sample count divided by 24 000
  within one audio frame

### Requirement: Word timestamps

The engine SHALL derive word timestamps from the model's duration output
(`w_ceil` of `full_text`) instead of a post-hoc character estimate: the frames
of every symbol inside a word range of the marked text are summed, converted to
seconds with the frame length observed from the decoded audio, and shifted by
the pauses the engine inserts before the chunk or word. Each timestamp SHALL
carry the word text and its `[start, end)` in seconds, and its char offsets SHALL
be translated through the codepoint map back to the normalized text the
application passed.

Timestamps SHALL be monotonic, non-overlapping, and inside `[0, duration]`; a
word with no frames SHALL get a zero-length interval at the previous end. If
the duration output or the frame ratio cannot be used, the engine SHALL fall
back to the proportional estimate at chunk granularity instead of failing
synthesis.

#### Scenario: Words stay in order inside the duration

- GIVEN a two-paragraph text synthesized successfully
- WHEN the timestamps are read
- THEN every word starts at or after the previous word's end, every end is at
  or before the reported duration, and the last word ends at the last spoken
  sample

#### Scenario: Offsets map back to the input text

- GIVEN normalized text with punctuation the engine maps (`—` to `-`)
- WHEN the timestamps are read
- THEN every `original_pos` pair lies inside the normalized text the adapter
  passed and covers the word it names

#### Scenario: A pause is included in the timeline

- GIVEN two paragraphs with a paragraph pause between them
- WHEN the timestamps are read
- THEN the first word of the second paragraph starts after the pause

### Requirement: Cancellation

The engine SHALL check a cancellation flag before every paragraph chunk and before
every flow/decoder window, drop the phrase and return a `gigaedge_cancelled`
error without writing a WAV. The engine SHALL remain usable after a
cancellation: a subsequent synthesis on the same instance succeeds.

#### Scenario: Cancel before the first window

- GIVEN a synthesis that has started and the flag was just set
- WHEN the engine reaches its next check
- THEN it returns `gigaedge_cancelled`, no WAV is written, and a new synthesis
  on the same engine succeeds

#### Scenario: Cancel while playing a long text

- GIVEN a synthesis of a multi-paragraph text
- WHEN the cancellation flag is set between chunks
- THEN the engine stops before the next chunk and the adapter reports the
  entry as cancelled

### Requirement: Typed errors and model identity

The engine SHALL expose typed errors for a missing bundle, a corrupt or
truncated file, an unsupported format, an unknown voice, impossible text, an
inference failure and a cancellation, and the application adapter SHALL map
them to the TtsError codes `bundle_not_installed`, `bundle_corrupt`,
`bundle_incompatible`, `voice_unknown`, `text_invalid`, `synthesis_failed` and
`gigaedge_cancelled` with Russian user-facing messages.

Model identity SHALL report the name `GigaEdge TTS`, the manifest `model_id`
and `bundle_version`, and the `upstream_revision`; the synthesis path MUST NOT
hash a file to produce it.

#### Scenario: Missing bundle maps to a download hint

- GIVEN no installed bundle
- WHEN synthesis is requested
- THEN the engine fails with `bundle_not_installed` and the message names the
  bundle directory and the Settings entry

#### Scenario: Model identity comes from the manifest

- GIVEN an installed bundle with `model_id` `tts.oss.1.0.0`
- WHEN the generation snapshot asks for the model identity
- THEN it reports `GigaEdge TTS`, that model id, the bundle version and the
  upstream revision without hashing

### Requirement: Licensing and attribution

The bundle SHALL ship the upstream `LICENSE.txt`, the upstream `NOTICE` and
every license text from `licenses/`, and the upstream files SHALL be copied
unmodified. The product SHALL credit the model in `README.md` and
`README.en.md` as *"Text-to-speech powered by GigaEdge TTS by Giga"* with a
link to the upstream model, and `gigaedge/NOTICE` SHALL record the
redistribution, the per-file licenses and the fact that no file was modified.

#### Scenario: The bundle carries every license text

- GIVEN the published `gigaedge-models-v1` release
- WHEN the bundle is assembled
- THEN it contains `LICENSE.txt`, `NOTICE` and every file of `licenses/`

#### Scenario: The attribution is present in both READMEs

- GIVEN the repository at the change's branch
- WHEN the Russian and the English READMEs are read
- THEN both carry the GigaEdge attribution line and the upstream link

### Requirement: Shared streaming contract

The engine SHALL implement `tts_engine::StreamingEngine`. Loading SHALL go
through the same verified bundle path as the inherent constructor and report a
missing, corrupt or incompatible bundle as the shared typed error variants.

The contract accessors SHALL report the engine identity `gigaedge-tts`, the
manifest sample rate, the manifest voices in manifest order with language
`ru`, the engine text profile `gigaedge::profile::PROFILE`, and the 500 ms
paragraph pause its paragraph splitter inserts, pinned to
`gigaedge::profile::CHUNK.pauses.paragraph_ms` by a unit test.

`synthesize` SHALL validate in order: the voice (an unknown id returns
`VoiceUnknown` with the requested id and the available ids), the text (empty,
whitespace-only or unreadable text returns `InvalidText`), then the
cancellation token. Nothing SHALL reach the sink before those checks pass.

After validation the engine SHALL own the text plan: it splits the normalized
text into paragraph chunks of at most 700 code points and 650 marked symbols
(sentence boundaries first, then word boundaries, then a hard split), stresses
and prepares each phrase, and emits every decoded acoustic window through the sink as soon as the
model returns it, instead of accumulating the utterance. Silence between chunks
SHALL be emitted as zero samples of the declared length. The input
spans SHALL be ignored: the Russian-only frontend renders no language segments
and no markup, and `<` and `>` are ordinary characters.

The cancellation token SHALL be polled before the first emit, before every
emitted window and after every sink call; after cancellation no further sink
call SHALL happen and the call SHALL return `Error::Cancelled`, leaving the
instance usable for a later call. `Summary::samples` SHALL equal the total
number of samples emitted, and `Summary::sample_rate` SHALL equal
`sample_rate()`.

#### Scenario: Identity and rate come from the bundle

- GIVEN a loaded bundle whose manifest rate is 24 000 Hz
- WHEN the contract accessors are read
- THEN `engine_id()` is `gigaedge-tts`, `sample_rate()` is 24 000 Hz,
  `voices()` lists the manifest voices with language `ru`, and
  `paragraph_pause()` is 500 ms

#### Scenario: Audio arrives progressively

- GIVEN a text of about ten engine chunks
- WHEN it is synthesized through the contract
- THEN the sink is called at least three times and the first call carries less
  than a third of the total samples

#### Scenario: A long paragraph stays one stream

- GIVEN a paragraph longer than 700 code points or 650 marked symbols
- WHEN it is synthesized through the contract
- THEN the engine emits its chunks into the same sink and no synthesis error
  names the 800-symbol model limit

#### Scenario: Cancellation from the sink stops the stream

- GIVEN a sink that cancels the token during its first call
- WHEN the engine reaches the next check
- THEN no further sink call happens, the call returns `Error::Cancelled`, and a
  following synthesis on the same instance produces audio

#### Scenario: Validation happens before audio

- GIVEN an empty text and an unknown voice
- WHEN the request is validated
- THEN `VoiceUnknown` wins over `InvalidText` and no sink call happens
- AND whitespace-only text with a known voice returns `InvalidText` with no
  sink call
- AND text without words (for example `!!!`) returns `InvalidText` with no
  sink call

#### Scenario: Spans are ignored without misrendering

- GIVEN the text `Функция Vec<T> и ссылка & значение.` with a `CodeBlock` span
  over `Vec<T>`
- WHEN it is synthesized through the contract
- THEN the call returns audio whose sample count matches `Summary::samples`,
  and the markup characters are handled as ordinary unsupported codepoints

### Requirement: Timed synthesis path

GigaEdge SHALL implement `tts_engine::TimedEngine` over the same paragraph-chunk
loop and acoustic timing data used by the inherent `synthesize` and
`StreamingEngine::synthesize` paths. Before a word enters the shared `words`
buffer, the engine SHALL convert its byte range in the normalized input text to
a codepoint range, convert millisecond timings to seconds, and remove `+`
stress hints from the word string. The last word SHALL end at the duration of
the produced audio. Validation order and cancellation checks SHALL match the
`StreamingEngine` path.

Paragraph chunks SHALL be the progress units: `(0, chunk_count)` before the
first chunk, one increasing report per finished chunk, and
`(chunk_count, chunk_count)` on success.

#### Scenario: Multibyte words use codepoint ranges

- GIVEN the normalized text `ёж мир` and model word frames for both words
- WHEN the engine fills the shared word buffer
- THEN the first word reports `start_char == 0`, `end_char == 2`, and the
  second `start_char == 3`, `end_char == 6`, not UTF-8 byte offsets

#### Scenario: Stress hints are absent from word text

- GIVEN a word whose normalized spelling contains a user-dictionary `+`
- WHEN the engine emits its `TimedWord`
- THEN `word` contains the spelling without `+` and its range still covers
  the original source word

#### Scenario: Timed audio matches streaming audio

- GIVEN a loaded bundle and one valid request
- WHEN the request is synthesized through `synthesize_timed` and through
  `StreamingEngine::synthesize`
- THEN both deliver the same samples and `Summary`, and the timed words' last
  `end` equals the audio duration

#### Scenario: Progress counts sentences

- GIVEN a text that the paragraph splitter divides into N chunks
- WHEN `synthesize_timed` succeeds
- THEN progress starts at `(0, N)` and ends at `(N, N)` with no decreasing
  `done`

### Requirement: Fixed speed prosody label

The engine SHALL set the `speed` prosody label before it is passed to
`full_text.onnx`. When the voice exposes a `speed` feature, every symbol of a
letter token SHALL carry the fixed label `2`, further bounded by that feature's
`embedding_dims` so the value stays a valid label for the voice. Rows that do
not belong to a letter (spaces, punctuation, pauses) are outside this
requirement. The model's predicted label SHALL be ignored for this feature. A
voice without a `speed` feature SHALL be unaffected. An explicit
`force_feature_label_dict` value or a `question_label_dict` value for `speed`
SHALL remain authoritative and MUST be applied after the fixed label. Other
prosody features are not bounded.

#### Scenario: Prediction is ignored

- GIVEN a voice whose `speed` feature has five labels
- AND a token whose `speed` argmax is any label from `0` to `4`
- WHEN the prosody labels are built
- THEN every symbol of that token carries the label `2`

#### Scenario: The fixed label respects embedding_dims

- GIVEN a voice whose `speed` feature has fewer than three labels
- WHEN the prosody labels are built
- THEN the token carries the largest valid label for that feature

#### Scenario: Explicit speed override wins

- GIVEN a voice whose `force_feature_label_dict` sets `speed` to `1`
- WHEN the prosody labels are built from a token whose argmax is `0`
- THEN the token carries the label `1`, not the fixed `2`

#### Scenario: Voice without speed is unchanged

- GIVEN a voice whose `feature_names` do not contain `speed`
- WHEN the prosody labels are built
- THEN the other feature labels keep their predicted values and no fixed
  `speed` label is applied

### Requirement: Chunk termination

The engine SHALL terminate every paragraph chunk before the acoustic stage.
When the chunk text, ignoring trailing whitespace and closing quotes or
brackets, does not end with `.`, `!` or `?`, the engine SHALL append `.` to the
text it passes to the stresser and the model. The appended mark SHALL NOT
change the source ranges of the words or the pause after the chunk: a piece
cut at a comma or a space keeps the chunker's clause or word pause. A chunk
that already ends with a sentence-final mark SHALL be unchanged by the
termination step.

#### Scenario: A chunk cut at a semicolon

- GIVEN a paragraph chunk whose last non-space character is `;`
- WHEN the chunk reaches the acoustic stage
- THEN the text ends with `.`
- AND the word source ranges are unchanged

#### Scenario: A terminated chunk is untouched

- GIVEN a paragraph chunk ending with `.`, `!` or `?`
- WHEN the chunk reaches the acoustic stage
- THEN no mark is appended

#### Scenario: A closing quote after the mark

- GIVEN a paragraph chunk ending with a sentence mark followed by a closing
  quote or bracket
- WHEN the chunk reaches the acoustic stage
- THEN no mark is appended

#### Scenario: A cut chunk keeps the chunker's pause

- GIVEN a chunk cut mid-sentence at a comma or a space
- WHEN the chunk is terminated
- THEN the pause after the chunk is the chunker's clause or word pause, not
  the sentence pause

#### Scenario: A closing quote without a mark

- GIVEN a paragraph chunk ending with a closing quote or bracket and no
  sentence mark
- WHEN the chunk reaches the acoustic stage
- THEN a `.` is appended after the closing quote or bracket
- AND the word source ranges are unchanged

### Requirement: Duration collapse recovery

The engine SHALL treat a chunk of at least 16 text symbols as having a
collapsed duration prediction when the `w_ceil` values returned by `full_text`
average below 2.0 frames per position. Before using those durations, it SHALL
retry `full_text` with `bert_emb` scaled by the first factor in the descending
sequence `[0.9, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3, 0.2, 0.1, 0.0]` that yields a
non-collapsed average. The retry SHALL reuse the `text_emb` produced by
`text_qf0`; it SHALL NOT change the text, its symbols, or the source ranges used
for word timestamps.

If no factor yields a non-collapsed average, the engine SHALL use the attempt
with the largest average and SHALL still synthesize the chunk. A chunk whose
first `full_text` call is not collapsed SHALL NOT be retried, so its output
stays unchanged. The engine SHALL log a warning whenever the recovery path is
taken.

#### Scenario: Reported CTC paragraph recovers

- GIVEN a normalized paragraph containing the reported CTC explanation
- WHEN `full_text` returns an average below 2.0 frames per position for the
  chunk
- THEN the engine retries with scaled `bert_emb` and uses a non-collapsed
  duration output
- AND the span before the paragraph's last sentence reads at most 8 vowels/s

#### Scenario: Normal chunk is not retried

- GIVEN a chunk of at least 16 symbols whose first `full_text` call averages
  2.5 frames per position
- WHEN the chunk is synthesized
- THEN `full_text` is called once with the original BERT input
- AND no recovery warning is logged

#### Scenario: Short chunk is not checked

- GIVEN a chunk with fewer than 16 text symbols
- WHEN its `w_ceil` average is below 2.0 frames per position
- THEN the engine does not treat it as collapsed and does not retry

#### Scenario: No scale recovers

- GIVEN a collapsed chunk for which every retry scale still averages below 2.0
- WHEN the recovery loop finishes
- THEN the engine keeps the attempt with the largest average
- AND synthesis still produces audio

