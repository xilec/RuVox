## 1. Lock the target reading

- [x] 1.1 Add a `TrackedText` unit test that supersedes an interior quote replacement and checks the span mapping.
- [x] 1.2 Add a GigaEdge pipeline test for inline code containing `'` and add the construct to the alphabet guard.

## 2. Implementation

- [x] 2.1 Add `TrackedText::replace_byte_ranges_absorbing_replacements`.
- [x] 2.2 Feed every inline-code span through the absorbing replacement in one batch.
- [x] 2.3 Move the span reading into `read_inline_code` without changing its rules.

## 3. Verification

- [x] 3.1 `cargo test --manifest-path tts-normalize/Cargo.toml` green (1208 unit tests, corpus included).
- [x] 3.2 `cargo fmt --check` and `cargo clippy --manifest-path tts-normalize/Cargo.toml --all-targets --no-deps -- -D warnings` clean.
- [x] 3.3 Confirm the reported source line normalizes without backticks on GigaEdge.
- [x] 3.4 `src-tauri` golden fixtures: register the GigaEdge profile in the golden harness and add `gigaedge/inline_code_folded_apostrophe`; the app crate cannot be built in the sandbox (missing pkg-config Wayland), CI runs the suite.

## 4. Wrap up

- [x] 4.1 `CHANGELOG.md` `[Unreleased]` note.
- [x] 4.2 Archive the change and sync the delta into `openspec/specs/text-pipeline/spec.md`.
- [x] 4.3 Reviewer pass over the branch diff.
