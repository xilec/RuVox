# Design

## Where the implementation lives

The trait implementation sits in `gigaedge/src/contract.rs`, next to the engine
module, and reuses the engine's own sentence splitter, stresser and acoustic
model instead of duplicating the synthesis loop. The fields the sibling module
needs (`bundle`, `model`, `stresser`, `alphabet`, `sentence_params`,
`contract_rate`, `voices`) are `pub(crate)`: engine internals stay private to
the crate, the contract module reads them directly.

The engine stores the validated `SampleRate` and the `Voice` list at load, so
the contract accessors are cheap and cannot fail after a successful load. The
manifest rate is rejected as a zero-rate bundle at load, which keeps
`sample_rate()` infallible.
`paragraph_pause()` reports the sentence pause its splitter actually inserts;
`the_splitter_pauses_follow_the_planning_data` pins that value to
`gigaedge::profile::CHUNK.pauses`, so the accessor and the emitted silence
cannot drift apart.

## Incremental emission

The inherent `synthesize` API stays buffered for the application adapter; the
streaming contract path emits each decoder window through the sink as soon as
`next_chunk` returns it. The sentence pause is emitted as a zero-filled chunk
of the declared length, so accounting and G3 both see the silence. The token is
polled before the first emit, before every window, after every sink call (a
sink may cancel from inside its own call) and before each pause chunk.

Spans are accepted and ignored. The Russian-only frontend has no language
segments and no markup; `<` and `>` are ordinary characters and are dropped by
the voice alphabet like any other unsupported codepoint, so a `CodeBlock` span
needs no special rendering.

## The G9 collector check

The contract's collector scenario says a host receives "the samples the sink
would have received". Read literally as equality with a second streaming call,
that requires deterministic audio length. GigaEdge's `full_text` graph draws
`noise_scale_w` duration noise, so the same text returns a different number of
samples on every call — an upstream model property, not an engine bug. The
alternative (seeding or averaging the noise) would change the model's output.

The rule therefore checks what is observable and meaningful: the collector
synthesizes its own audio, returns non-empty samples in the sink range, and
adds no failure mode. Determinism is not one of the twelve guarantees, and no
host depends on it.
