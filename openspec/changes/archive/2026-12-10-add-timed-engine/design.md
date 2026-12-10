## Context

Stages 1–4 of epic #415 shipped `tts-engine`, its G1–G12 conformance suite and
`StreamingEngine` implementations for TeraTTSv2 and GigaEdge. The desktop
adapters still use each crate's inherent API because they need word timings for
per-word highlighting; the adapter also owns TeraTTS's text planning and counts
its chunks for `synthesis_progress`. The shared contract has neither a timing
call nor a progress channel, so the adapters cannot migrate without losing
behavior. Both engines already have all the timing machinery internally — only
the shared surface is missing.

Constraints: one synthesis loop per engine (no second implementation that can
drift), no change to user-visible highlighting or error codes, all tooling via
`nix develop -c`, conformance suites are bundle-gated and must keep passing with
the bundle variable unset.

## Goals / Non-Goals

**Goals:**

- A host can ask a loaded engine for audio plus word timings through one trait
  method, with the same guarantees as the streaming path.
- The app adapters contain no engine-specific text planning.
- TeraTTS and GigaEdge keep one code path for inherent, streaming and timed
  synthesis; the timed result is identical to what the inherent API produced.

**Non-Goals:**

- Piper, Silero, `ttsd`, the frontend and the `word-highlight` UI stay untouched.
- No new duration model and no change to original-text offset mapping.

## Decisions

**1. Extension trait, not a wider base trait.** `TimedEngine: StreamingEngine`
adds `synthesize_timed(input, voice, cancel, sink, words, progress) -> Result<Summary>`.
`words` is an append-only out-buffer; `progress` reports `(done, total)` in
engine chunks. Rejected: putting words in `Summary` (every untimed call would
pay the duration predictor) and a standalone trait (would duplicate every
streaming guarantee).

**2. Shared `TimedWord` type.** `tts-engine` owns `{ word, start, end,
start_char, end_char }` with codepoint ranges; `teratts::timestamps::Word`
becomes a re-export. Rejected: per-engine word structs in the host — each
adapter would need its own byte/char/error mapping, which is the glue being
removed.

**3. Progress is a callback, not part of the audio sink.** The sink stays
`&mut dyn FnMut(&[f32])`, so G9 and the `suite!` macro stay valid. The `ipc-commands`
spec counts synthesized chunks in `synthesizing`, and only the engine knows
those boundaries; the callback carries them from the existing loop. Rejected:
inferring chunk totals in the adapter from text length (engine-specific
planning in the host) and adding progress to `StreamingEngine` (breaks every
existing implementation and test).

**4. One internal loop per engine.** TeraTTS's contract methods delegate to a
private `synthesize_impl` with optional word/progress outputs; GigaEdge's
inherent `synthesize`, `StreamingEngine::synthesize` and timed method all call
one shared streaming routine. Validation order and cancellation checks stay in
that routine. Rejected: wrapping the inherent API in the trait (loses streaming)
and copying the loop into `contract.rs` (two timelines to keep in sync).

**5. Adapters hold `&mut` safely.** GigaEdge already wraps the engine in a
blocking mutex; TeraTTS changes its loaded slot from `Arc<Engine>` to
`Arc<BlockingMutex<Engine>>` so the trait's `&mut self` call can run inside
`spawn_blocking`. Rejected: interior mutability in the trait (weakens G10) and
`Arc::get_mut` (fails while warmup holds a clone).

**6. Conformance stays additive.** New named timed rules and a `timed_suite!`
macro opt in only engines that implement the extension; `suite!` and its twelve
tests are untouched. Rejected: extending `suite!` with timing rules, which
would force every `StreamingEngine` (including stubs) to implement timing.

## Risks / Trade-offs

- [Timestamp drift between timed and inherent paths] → both paths call the same
  timing builder; golden tests compare their outputs.
- [GigaEdge byte→codepoint conversion shifts ranges] → conversion happens once,
  on the engine side, with a unit test over multibyte text and stress marks.
- [TeraTTS adapter planning tests lose their home] → the planning behavior is
  already pinned in `teratts/tests/`; adapter tests that only re-check it are
  removed, timestamp/error-mapping tests stay.
- [Progress totals change for GigaEdge] → sentences become the chunk unit,
  reported from the same loop, so the frontend still receives `(0,total)`
  before the first unit and `(total,total)` at the end.
- [Bundle-gated suites skip locally] → unit-tier tests cover the new
  conversion/validation logic without a bundle; CI runs the gated suites.

## Migration Plan

1. Add the shared word type, trait, timed conformance rules and macro in
   `tts-engine`.
2. Implement the trait in `teratts` and `gigaedge` through their shared loops.
3. Migrate both `src-tauri` adapters, keeping mapping, WAV/Opus, error codes and
   progress events.
4. Add the CHANGELOG note, run the gates, sync specs and archive the change.
   Rollback is a branch revert; no persisted data or on-disk schema changes.

## Open Questions

None. The trait signature and progress units are fixed above so implementation
can proceed without further decisions.
