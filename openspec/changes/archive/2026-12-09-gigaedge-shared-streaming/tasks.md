# Tasks

- [x] 1.1 Implement `StreamingEngine` for `gigaedge::Engine` (identity, rate, voices, profile, paragraph pause).
- [x] 1.2 Stream each decoded acoustic window through the sink; emit inter-sentence silence as zero samples.
- [x] 1.3 Validate voice → text → cancellation before the first sink call; keep the instance usable after cancellation.
- [x] 1.4 Add `gigaedge/tests/conformance.rs` with `suite!(gigaedge::Engine, "GIGAEDGE_BUNDLE")`.
- [x] 2.1 Relax the G9 collector rule to what a stochastic duration predictor allows, with the rationale in the rule comment and the change design.
- [x] 2.2 Add the `gigaedge-engine` delta for the shared contract and incremental emission.
- [x] 2.3 Add the `[Unreleased]` changelog note.
- [x] 3.1 Run the twelve conformance rules against the real bundle.
- [x] 3.2 Archive the change with the synced spec.
