# Design

## Chunk source

`split_paragraph_chunks` is a separate text-stage function, not a new mode of
`split_sentences`. Paragraph ranges come from blank lines; a short paragraph is
one chunk. A long paragraph is passed through the existing sentence splitter,
whose model-cost limit clamps each candidate piece to 400, then adjacent pieces
are merged while the combined range stays within 700 raw code points and 650
marked symbols. This keeps sentence punctuation and word boundaries in the
existing, tested splitter and avoids duplicating its cut order.

The chunk has two budgets: at most 700 raw code points and at most 650
estimated marked symbols (source characters plus one pause per punctuation
character). The 650 cap leaves 150 of the model's 800 symbols for pause marks
and the token reserve, and keeps the frame/position product below the
decoder guard; the pathological `"а. "` paragraph test pins it.

## Pause policy

A short paragraph chunk carries the 500 ms paragraph pause. A long paragraph's
inner cuts carry the sentence/clause/word pause chosen by the splitter, and the
last piece of the paragraph carries the paragraph pause. The engine emits the
pause after a chunk exactly as it emitted sentence pauses before, so word
timestamps and cancellation keep the same shape.

## Noise

The voice's `noise_scale` and `noise_scale_w` are still parsed and validated as
part of the bundle, but the engine overrides them with 0.0 at load. This is a
deliberate product default: deterministic audio made the 10-text comparison
repeatable and the experiment showed no quality gain from positive noise. The
setter remains on `AcousticModel` for benchmark harnesses.

## Rejected alternatives

- **Keep 180-character sentences** — simplest, but the measured rate/F0
  variation was 7x the paragraph variation at the 180 limit.
- **Carry acoustic state between sentences** — tested, only changed the
  waveform, not rate/F0, and blocks parallel synthesis.
- **Send 700-code-point chunks without sentence grouping** — cuts a paragraph
  at every sentence and adds unnecessary model starts; grouping keeps the
  paragraph as the unit.
- **Raise the model limit instead of chunking** — the 800-symbol limit is a
  property of the exported graph; changing it is outside the engine.
