## 1. Engine progress path

- [x] 1.1 Add `SileroNative::synthesize_with_progress` and route `synthesize`
  through it with a no-op callback.
- [x] 1.2 Report `(0, total)` before the first chunk and `(done + 1, total)`
  after each top-level chunk; keep the streaming contract silent.

## 2. Application adapter

- [x] 2.1 Extract one `run_synthesis` helper and implement `synthesize_spans`
  with the queue's `ProgressSink`.
- [x] 2.2 Keep the plain `synthesize` entry point on `ProgressSink::silent`.

## 3. Tests and documentation

- [x] 3.1 Extend the bundle-gated long-text test to assert the first, last and
  monotonic progress reports.
- [x] 3.2 Add the `[Unreleased]` CHANGELOG note.
- [x] 3.3 Run `cargo fmt`, scoped clippy, the Silero suite and the app lib
  check; archive this change and sync the spec.
