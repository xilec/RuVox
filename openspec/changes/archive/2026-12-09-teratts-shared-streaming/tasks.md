# Tasks

- [x] 1.1 Add `teratts::plan` with `segments_for` and `neutralize_code_markup`, moved from the application adapter.
- [x] 1.2 Switch the adapter to the crate helpers and delete its copies.
- [x] 1.3 Add planning tests: mixed ru/en spans, two annotated words merged, punctuation-only gap, code span with `<>&`, malformed spans.
- [x] 2.1 Implement `StreamingEngine` for `teratts::Engine` with the bundle voices, 44.1 kHz and the 250 ms paragraph pause.
- [x] 2.2 Bridge the `CancelToken` to the streaming synthesis and emit every part through the sink with zero-sample pauses.
- [x] 2.3 Validate voice, then text, before the first emit; keep the instance usable after cancellation.
- [x] 2.4 Add `teratts/tests/conformance.rs` with `suite!(teratts::Engine, "TERATTS_BUNDLE")`.
- [x] 3.1 Run the twelve rules against the real bundle.
- [x] 3.2 Archive the `teratts-engine` delta with the synced spec.
