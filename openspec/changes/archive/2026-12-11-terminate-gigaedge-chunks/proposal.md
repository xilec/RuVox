## Why

GigaEdge's duration model reads a chunk several times faster when its text
does not end with a sentence-final mark. The paragraph chunker cuts an
over-long paragraph at a sentence boundary, at a word boundary or at `;`, so a
chunk that continues in the next one reaches the acoustic stage without a
final `.`, `!` or `?`. The model then compresses the whole utterance: the same
23 words took 4.98 s without the mark and 8.22 s with it, and a 500 ms word
became 299 ms. The listener hears a sudden acceleration on exactly those
paragraphs (the reported «Метрика усреднена…» case).

## What Changes

- Terminate every paragraph chunk before the acoustic stage: when the chunk
  text, ignoring trailing whitespace and closing quotes/brackets, does not end
  with `.`, `!` or `?`, append `.` to the text passed to the stresser and the
  model.
- Keep the appended mark out of the word source ranges: the word timings and
  the highlighting stay byte-exact to the normalized text.
- Add a pure unit test for the terminal-mark check and a bundle-gated
  regression test that compares the same text with and without a terminal
  mark, and with `;`.
- Record the behavior in the `gigaedge-engine` spec and in `CHANGELOG.md`.

## Capabilities

### New Capabilities

<!-- None. This is a bounded adjustment of an existing engine. -->

### Modified Capabilities

- `gigaedge-engine`: the acoustic stage gains a chunk-termination guarantee.

## Impact

- `gigaedge/src/engine.rs` (`stream_phrase`, a private helper and its tests) and
  `gigaedge/tests/termination.rs`.
- No bundle format, ONNX graph, IPC or UI change. A chunk that already ends
  with a sentence mark is byte-identical to before.

## Non-goals

- Changing the paragraph chunker or its length budgets.
- Re-punctuating the source text or the word timings.
- A user-facing setting.
