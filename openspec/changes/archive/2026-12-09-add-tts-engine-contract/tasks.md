## 1. Contract crate

- [x] 1.1 Move `Span`/`SpanKind` into `tts-contract/src/span.rs` and re-export
  them; make `tts-normalize` re-export the same types at
  `pipeline::{Span, SpanKind}` so no caller changes. Verify:
  `cargo test --manifest-path tts-contract/Cargo.toml`,
  `cargo test --manifest-path tts-normalize/Cargo.toml`.
- [x] 1.2 Add the `tts-engine` crate with `SampleRate`, `Voice`, `CancelToken`,
  `SynthesisInput`, `Summary`, the shared `Error` and the `StreamingEngine`
  trait (with the G1–G12 documentation and the provided
  `synthesize_to_buffer`). Verify: `cargo doc -p tts-engine --no-deps` renders
  every guarantee.
- [x] 1.3 Register the crate in the workspace, in the task runner
  (`just test-engine`, included in `just test`) and in the CI Rust job
  (paths filter and test step).

## 2. Conformance suite

- [x] 2.1 Implement the report (`Report`, `ScenarioFailure`, wrapped rendering
  with the guarantee id and scenario observations).
- [x] 2.2 Implement the twelve generic rules against the host use-case list;
  keep the fixtures model-free (texts, spans, recording sink, temporary bundle
  layouts).
- [x] 2.3 Implement the `suite!` macro: one `#[test]` per rule, one lazily
  loaded engine per binary, skip when the environment variable is unset.
- [x] 2.4 Add the stub-engine self-check: all twelve rules fail with a rendered
  report, and a macro-expansion test compiles the twelve generated tests.

## 3. Documentation and specs

- [x] 3.1 Update `AGENTS.md` (project layout) and `docs/development.md`
  (structure and test commands) for the new crate.
- [x] 3.2 Write the `tts-engine` capability delta — the trait, the shared
  types, the error enum, the guarantees, the conformance suite and the span
  move.

## 4. Validation

- [x] 4.1 `cargo fmt --all -- --check` and
  `cargo clippy --workspace --all-targets --no-deps -- -D warnings`.
- [x] 4.2 Rust tests green: `tts-engine` (harness self-check and macro),
  `tts-contract`, `tts-normalize`, `src-tauri` (golden and integration).
- [x] 4.3 `cargo doc -p tts-engine --no-deps` and the crate's rustdoc links
  render without warnings.
- [x] 4.4 OpenSpec: `openspec validate add-tts-engine-contract --strict` and
  `openspec validate --specs --strict`.
- [x] 4.5 Archive the change into `openspec/changes/archive/` with the synced
  `tts-engine` spec, and commit the archive with the implementation.

_Completed 2026-12-09: `cargo fmt`; workspace clippy clean; `tts-contract` 22, `tts-normalize` 1116 + corpus 3, `tts-engine` 1 self-check + 12 macro tests, `src-tauri` suite green; `cargo doc` clean; `openspec validate --all --strict` 29 items; change archived with the implementation._
