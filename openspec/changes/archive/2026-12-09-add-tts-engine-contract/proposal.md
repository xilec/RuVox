## Why

RuVox now has three in-process engines that do the same job — `teratts`,
`gigaedge` and `silero-native` — with no shared runtime contract:

| | `teratts` | `gigaedge` |
|---|---|---|
| availability | `voices() -> &[Voice]` (id + language) | `voice_ids() -> Vec<String>` |
| rate | `synth::SAMPLE_RATE` constant (44.1 kHz) | `sample_rate()` |
| synthesis | `synthesize_segments`, `synthesize_stream` (per-part callback), `synthesize_stream_with_timestamps` | `synthesize`, `synthesize_with_progress` — one complete buffer, no streaming |
| cancellation | `&AtomicBool` | `&dyn Fn() -> bool` |
| errors | `Error` with seven variants | `Error` with the same seven variants, redeclared |
| text processing | segments built by the caller, chunk policy passed in, markup tags honoured | sentences split internally, no language segments, alphabet-driven |

Every in-process host therefore carries engine-specific glue. The concrete case
is the DSH plugin sidecar (`xilec/dsh-ru-tts`, `service/src/engine.rs`): it
builds `teratts::Segment`s from pipeline spans, replaces `<`/`>` inside code
spans because the engine treats them as markup, passes `profile.chunk` into the
engine, keeps two cancellation mechanisms and two error enums, and cannot get
progressive audio from `gigaedge` at all — so a progressive host would have to
re-implement the 400-codepoint chunk bound and the 500/150 ms pauses that
`tts-normalize` declares. That knowledge lives in the engine, not in the host,
and every host copy drifts silently.

Issue #415 asks for one engine-level contract. This change is its first stage:
the contract crate and its conformance suite, below every engine and above no
concrete model.

## What Changes

- A new workspace crate `tts-engine`, next to `tts-contract`:
  - `StreamingEngine` — the streaming-first trait: `load`, `engine_id`,
    `sample_rate`, `voices`, `text_profile` and one `synthesize` that emits mono
    `f32` samples through a sink; `synthesize_to_buffer` is a provided
    collector, not a second mode;
  - shared runtime types: `SampleRate` (`NonZeroU32` newtype), `Voice`,
    `CancelToken`, `SynthesisInput`, `Summary`;
  - one shared `Error` enum with the seven variants both engines already have,
    replacing the two copies when the engines adopt the trait;
  - a reusable conformance suite (`tts_engine::conformance`): one generic rule
    per guarantee (G1–G12), a `suite!` macro that expands to twelve named tests
    and loads the bundle once, and a report that names the rule, the failed
    scenario, the observation, the expectation and the fix hint.
- `Span` and `SpanKind` move from `tts-normalize` into `tts-contract` as plain
  data, so an engine accepts pipeline output without depending on the
  normalization crate. `tts-normalize` re-exports them at the old paths, so
  every existing host keeps compiling unchanged.
- The crate's documentation carries the guarantees G1–G12 verbatim, plus the
  host use cases the conformance scenarios are chosen against.

## Non-goals

- No engine implements the trait in this change; `teratts` and `gigaedge` adopt
  it (with engine-owned text planning and, for `gigaedge`, real incremental
  streaming) in the following changes.
- No model, bundle, acoustic or frontend change.
- No word timings in the contract (a later `TimedEngine` extension); the
  application keeps its own `TtsEngine` trait and its inherent engine APIs.
- No per-call speed scaling, no queue-level chunking, no replacement of the
  application-level trait.
- The DSH sidecar move to `Box<dyn StreamingEngine>` is a separate change in its
  own repository once the engine implementations land.

## Impact

- Affected specs: `tts-engine` (new capability). The span model in
  `position-mapping` already describes the behavior, so it needs no delta: the
  types only move to the shared crate and are re-exported.
- Affected code: `tts-contract` (new `span` module), `tts-normalize`
  (re-export only), root `Cargo.toml` workspace member, `justfile`
  (`test-engine`), `AGENTS.md` layout, `docs/development.md` commands.
- No user-visible behavior change: no engine code runs differently, no UI
  surface changes.
