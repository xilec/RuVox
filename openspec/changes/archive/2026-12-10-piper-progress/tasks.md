## 1. Chunk driver

- [x] 1.1 Add `synthesize_chunked_with_progress` and route
  `synthesize_chunked` through it with a no-op callback.
- [x] 1.2 Report `(0, total)` before the first chunk and `(done + 1, total)`
  after each chunk.

## 2. Application adapter

- [x] 2.1 Extract one `run_synthesis` helper and implement `synthesize_spans`
  with the queue's `ProgressSink`.
- [x] 2.2 Keep the plain `synthesize` entry point on `ProgressSink::silent`.

## 3. Tests and documentation

- [x] 3.1 Add a driver unit test for the first, last and monotonic progress
  reports.
- [x] 3.2 Add the `[Unreleased]` CHANGELOG note.
- [x] 3.3 Run `cargo fmt`, scoped clippy, the Piper suite and the app lib check;
  archive this change and sync the spec.
