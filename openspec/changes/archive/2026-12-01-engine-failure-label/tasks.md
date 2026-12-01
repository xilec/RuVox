## 1. Specs

- [x] 1.1 Add the `queue-lifecycle` MODIFIED delta for "Persisted failure
  reason": the reason is the engine's message, and the sidecar transport label
  is not attached to an in-process engine's failure.
- [x] 1.2 Keep every existing scenario name so the archive replaces the
  requirement cleanly.

## 2. Implementation

- [x] 2.1 `src-tauri/src/commands/synthesis.rs`: `engine_failure_reason` returns
  the message part for a non-`Silero` engine and the full display otherwise; use
  it at both places where a failed engine run becomes a stored failure.
- [x] 2.2 Unit tests: an in-process message keeps no label, the sidecar keeps
  its label and code, a transport failure is stored whole.
- [x] 2.3 Add the `[Unreleased]` CHANGELOG entry.

## 3. Validation

- [x] 3.1 `cargo test --manifest-path src-tauri/Cargo.toml synthesis_tests`.
- [x] 3.2 `cargo fmt --check` and `cargo clippy --all-targets`.
- [ ] 3.3 `openspec validate engine-failure-label --strict`, archive the change,
  `openspec validate --specs --strict`.
