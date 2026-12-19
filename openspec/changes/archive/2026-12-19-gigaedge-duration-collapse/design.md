## Context

`full_text.onnx` computes both the acoustic features and `w_ceil` (frames per
symbol). Its duration branch includes a GRU over `bert_emb` whose final hidden
state is projected into one global vector added to every symbol of the text
encoder. The final GRU state is saturated near ±1 and sensitive to the input
text; for the reported CTC paragraph the projection became about ten times
larger than usual. That time-invariant vector drives the duration flow to a
nearly constant sub-frame value, so `w_ceil` becomes `1.0` for every position
and the length regulator emits one frame per symbol.

The acoustic graph exposes only the integer `w_ceil`, not the raw durations.
On the shipped model a normal multi-symbol chunk averages about 2.5–2.8 frames
per position (blanks included), while collapsed chunks measured 1.0–1.5. The
same text with commas removed, or cut into smaller pieces, averaged 2.5–2.8
and read normally; a 128-character cut piece still collapsed, so chunk length
alone is not the trigger.

## Goals / Non-Goals

**Goals**

- Detect the collapsed duration prediction before the length regulator uses it.
- Recover normal speech for the affected chunk without changing normal output.
- Keep the recovery deterministic and keep the engine usable for valid text even
  if no retry scale recovers.

**Non-Goals**

- Retraining or repairing `full_text.onnx`.
- Reducing the paragraph chunk limit or changing paragraph-mode chunking.
- Reworking unrelated tempo fixes (speed label, chunk termination, table
  normalization).

## Decisions

### D1. Check the average `w_ceil` after `full_text`

The raw duration head is not an output of the shipped graph. `w_ceil` is
already the value that reaches the length regulator, and a collapse shows up
there as near-1.0 every position. A chunk is treated as collapsed when it has
at least 16 text symbols and its `w_ceil` average is below 2.0 frames per
position. Normal chunks measured at least 2.5; all reported collapsed variants
measured 1.0–1.5, leaving margin on both sides. The minimum-symbol guard keeps
very short chunks (whose averages are naturally noisy) out of the check.

### D2. Retry with scaled `bert_emb` only for `full_text`

In `full_text.onnx`, `bert_emb` is consumed only by the GRU that produces the
global conditioning vector; per-position BERT content is already carried by
`text_emb` from `text_qf0`. Rerunning `full_text` with `bert_emb` multiplied by
0.9, 0.8, … 0.0 breaks the saturated final state while reusing `text_emb` and
the text alignment unchanged. The first scale producing a non-collapsed
average is used. For normal chunks the original call with scale 1.0 runs once
and the output is untouched.

Rejected alternatives:

- Reducing `MAX_PARAGRAPH_CHARS` or reverting to sentence-mode chunking: a
  128-character piece still collapsed, so splitting would reduce the
  probability but not remove the defensive check, and it would change normal
  paragraph prosody.
- Always using zeroed BERT conditioning: it recovered the reported chunk but
  shifted a normal chunk's duration by about 12%.
- Scaling `w_ceil` or `length_scale` after collapse: it would restore length
  but keep uniform one-frame symbol pacing and hide the cause instead of
  repairing the prediction.

### D3. Keep the best attempt if every scale collapses

If no scale produces a non-collapsed average, the engine keeps the attempt
with the largest average and logs a warning, rather than rejecting a valid
text. The scan is deterministic, so zero-noise synthesis stays bit-identical
between runs.

### D4. Test the class, not one string

Unit tests pin the collapse predicate. The bundle-gated tempo regression uses
the reported raw paragraph, runs the real normalizer and engine, and checks
that the text before its final sentence reads below 8 vowels/s; before the
recovery it measured above 10.

## Risks / Trade-offs

- The collapsed chunk now uses a scaled BERT conditioning vector, so its
  prosody differs slightly from an unbroken model prediction. This is the
  trade-off for intelligible speech; normal chunks are unaffected.
- The check is tuned to the shipped voice's average frame rate. A future voice
  with a much lower normal frame rate would need the threshold revisited; the
  engine currently fixes speed at 1.0.

## Migration Plan

No data or API migration. The change only affects synthesis of a chunk that
would otherwise be unintelligible.
