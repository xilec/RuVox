## 1. Event queue

- [x] 1.1 Add a bounded, ordered event queue inside `e2e_bridge.rs` with monotonic sequence numbers and filtering to the three bundle download event names
- [x] 1.2 Tap the shared emitter in `build_engine` behind `#[cfg(feature = "e2e-bridge")]` so every engine's bundle events are recorded without changing production download code

## 2. Poll endpoint

- [x] 2.1 Route `POST /events` through the existing HTTP framing, deserializing `{ "cursor": u64 }` and returning `{ "events": [...], "next_cursor": u64 }` with a 256-event page cap
- [x] 2.2 Extend `OPTIONS` preflight and wrong-method handling to `/events` while keeping the loopback Origin allowlist unchanged

## 3. Tests

- [x] 3.1 Add feature-gated Rust tests for emit order, unchanged payloads, cursor paging, idle polls, overflow, unrelated events and the HTTP contract
- [x] 3.2 Add a no-feature Rust test asserting the bridge and event replay symbols are absent

## 4. Validation

- [x] 4.1 Run `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` both with and without `e2e-bridge`
- [x] 4.2 Run `cargo test --lib` both with and without `e2e-bridge` and `openspec validate --specs --strict` (CLI 1.6.0)
