## 1. Lock the reading

- [x] 1.1 Add a pipeline unit test for indented and double-spaced numbered-list markers.
- [x] 1.2 Add a pipeline unit test for doubled spaces on headings, bullets, blockquotes, task-list checkboxes and templates.
- [x] 1.3 Add the GigaEdge golden fixture `gigaedge/nested_numbered_list` (input, expected, char_map).
- [x] 1.4 Add a regression test that escaped line-start markers (`\#`, `\+`, `1\.`) stay literal.

## 2. Implementation

- [x] 2.1 Extend `re_md_list_number` with optional leading horizontal indentation.
- [x] 2.2 Add `replace_markdown_structure` using the absorbing span replacement.
- [x] 2.3 Route heading, blockquote, bullet, task-list, footnote, template and numbered-list marker passes through the helper.
- [x] 2.4 Leave whole-line setext and reference-definition constructs on `tracked.sub`.
- [x] 2.5 Skip a marker match that overlaps a non-whitespace committed replacement.
- [x] 2.6 Precompute non-whitespace replacement ranges once per structural pass so the skip check stays linear.

## 3. Verification

- [x] 3.1 Run `cargo test --manifest-path tts-normalize/Cargo.toml` (1221 unit tests plus corpus).
- [x] 3.2 Check formatting with `rustfmt --edition 2024 --check` and run clippy for `tts-normalize`.
- [x] 3.3 Run the `src-tauri` golden fixture suite and span invariants.
- [x] 3.4 Confirm the reported history entry normalizes without «один.» / «два.» markers and every GigaEdge chunk stays within the normal tempo range.
- [x] 3.5 Add the `[Unreleased]` CHANGELOG note.
- [x] 3.6 Validate and archive the change with the pinned OpenSpec CLI, then run the reviewer pass.
- [x] 3.7 Address the reviewer finding: keep escaped markers literal and add the footnote doubled-space test.
- [x] 3.8 Add a 128 KB Markdown-list release perf lock and verify the perf suite.

## 4. Wrap up

- [x] 4.1 Commit the implementation and the archived change to the task branch.
- [x] 4.2 Report the result to the user.
