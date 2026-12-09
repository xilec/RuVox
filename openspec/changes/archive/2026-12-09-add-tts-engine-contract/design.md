## Context

Issue #415 proposes one engine-level contract shared by the in-process engines.
The application already has its own `TtsEngine` trait (`src-tauri/src/tts/engine.rs`),
and the text pipeline already has a data contract (`tts-contract`). The new
piece sits between them: an engine receives normalized text plus span
annotations and returns audio, without the host knowing how the engine splits,
renders or pauses.

Three engine crates exist today with three different surfaces. `teratts`
splits work into caller-built `Segment`s, takes a `ChunkPolicy` from the
caller, honours `<ru>`/`<en>` markup, and streams through a callback; `gigaedge`
splits sentences itself, takes a `&dyn Fn() -> bool` cancellation closure and
returns one buffer; `silero-native` has a third shape. The DSH sidecar is the
first non-application host, and its adapter carries the `teratts`-specific
glue: `segments_for`, `neutralize_code_markup`, the chunk policy, an
`AtomicBool`, and a local error enum.

## Goals / Non-Goals

Goals:

- One trait a host can hold as `Box<dyn StreamingEngine>` and drive one
  synthesis path for every engine.
- The engine owns text planning: sentence and chunk boundaries, span rendering,
  markup escaping and pauses. Silence is emitted as zero samples.
- Streaming is the default shape; a buffer is a collector.
- One error enum, one set of runtime types, one conformance suite that both
  engines can run against their gated bundles.

Non-goals for this change: implementing the trait in an engine (the next
changes), word timings (`TimedEngine` comes later), replacing the
application `TtsEngine` trait, acoustic or model changes, and the sidecar move
(a separate change in its own repository).

## Decisions

### Streaming-first trait with an infallible sink

`synthesize(&mut self, input, voice, cancel, sink: &mut dyn FnMut(&[f32]))`
takes `&mut self` and returns `Result<Summary>`. The sink cannot fail, so the
engine never has to thread a host error through its decode loop; a host that
must stop cancels the token (G5). A `Result`-returning sink would force every
engine to invent an error path for a callback that, in practice, only writes to
a socket or a buffer.

Rejected: `async` streams (`futures::Stream`). Both consumers are CPU-bound and
run engines on a blocking thread; a stream runtime dependency buys nothing and
makes cancellation a second mechanism. Rejected: a channel-based sink (adds
backpressure semantics no engine implements correctly today).

### Buffered output is a provided collector

`synthesize_to_buffer` is a default method over `synthesize`, not a second
trait method every engine must implement. This keeps one synthesis path
(an engine cannot drift between a buffered and a streaming implementation) and
still serves the many hosts that want one `Vec<f32>`.

### The contract crate sits below the engines, not in `tts-contract`

`tts-contract` is the data-only text contract (`TextProfile`, splitter, span
annotations) shared with the pipeline. Runtime concepts (cancel token, sink,
loaded engine, sample rate) would blur it, and the conformance suite would drag
test scaffolding into the crate the pipeline depends on. A separate
`tts-engine` crate keeps the layering: pipeline -> contract <- engine contract
<- engines -> hosts.

Rejected: putting the trait in `tts-contract` (blurs the data-only purpose);
putting it in each engine (the duplication the issue removes).

### Spans move into `tts-contract`

`Span` and `SpanKind` are plain data with no normalization dependency, and an
engine contract that accepts spans must not depend on `tts-normalize`.
`tts-normalize` re-exports them at their old paths so no caller changes. This
also keeps the "nothing here knows about a concrete engine" rule of
`tts-contract` intact.

### Conformance as generic functions plus a macro

The suite is a module of generic rule functions (`g1_...` … `g12_...`) plus a
`suite!(Engine, "ENV")` macro that expands to `#[test]`s. An engine opts in
with one line in its own test file; the bundle is loaded once per test binary
through `OnceLock<Mutex<Engine>>`, so the twelve tests serialize on one instance
and pay the model load once. The environment-variable skip matches the
existing bundle-gated tests, so CI without a bundle stays green.

Rejected: a `#[test]`-generating harness in a separate test framework
(proptest/insta) — the rules are procedural and stateful (cancellation,
progressive emission) and assertions on audio content are not portable across
engines. Rejected: a trait method `fn conformance(&self)` — tests belong to the
engine's test crate, not its library surface.

### Reports name the rule and the fix

A rule collects scenario failures and returns a `Report`; the macro panics with
`[G5] cancellation — 1 of 3 scenarios failed` followed by each scenario's
observation, expectation and hint. This was chosen over bare `assert!`s so a
future engine author can fix the code from the test output alone, and so a
shard reviewer sees which guarantee broke.

### Stub engine proves the harness fails

The crate ships a model-free stub engine and a test that runs all twelve rules
against it, asserting every rule fails and every report renders. This proves
the harness exists before an engine implements anything: a rule that silently
passes a do-nothing engine would be a harness bug, not an engine victory.

### `Send`, not `Sync`

The trait requires `Send` only. Engines are loaded and synthesized on a
blocking worker; `Sync` would demand interior guarantees (ONNX sessions are
already `Send`) that no consumer needs. `Box<dyn StreamingEngine>` passes
between threads; one in-flight call per instance is enforced by `&mut self`.

## Risks / Trade-offs

- The trait cannot express word timings, so the application keeps its own trait
  for now. Accepted: timings are a later extension (`TimedEngine`), and the
  issue explicitly keeps them out of the first slice.
- The sink is a `dyn FnMut`, which costs one indirect call per chunk. Accepted:
  chunks are audio-sized (thousands of samples), not per-sample.
- `load` is a static trait method with `Self: Sized`, so `dyn StreamingEngine`
  cannot be created without knowing the concrete type. Accepted: hosts choose
  the engine at startup, and a factory closure or enum covers the rest.
- The conformance suite runs against real bundles and is therefore slow
  (minutes) on teratts; it is bundle-gated and skips in CI, and individual
  rules can be filtered with `cargo test g4`.

## Migration Plan

1. Land the crate and the span move (this change).
2. Engines implement the trait one by one; each adopts the shared `Error` and
   deletes its local copy, and each adds one `suite!` line. Inherent APIs stay
   until the application adopts the trait.
3. The DSH sidecar moves to `Box<dyn StreamingEngine>` and drops its glue once
   the trait implementations are released.

Rollback: deleting the crate and the re-export restores the previous layout;
no engine or application code depends on it in this change.
