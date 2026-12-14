## 1. Backend bridge

- [x] 1.1 Add the `e2e-bridge` Cargo feature and gate all bridge code behind it.
- [x] 1.2 Add `RUVOX_DATA_DIR` at the single data-root source and cover both override and default paths with tests.
- [x] 1.3 Implement the localhost `/invoke` endpoint with explicit command dispatch and typed errors; test a known and an unknown command.
- [x] 1.4 Verify with and without `--features e2e-bridge` that the default build has no bridge listener.

## 2. Runner and fixtures

- [x] 2.1 Add the CDP client, harness shim, step screenshots, manifest writer and DOM layout metrics under `e2e/`.
- [x] 2.2 Add a local model-channel fixture server with a small verified manifest and payload.
- [x] 2.3 Add a smoke scenario that proves a real command result crosses the bridge and produces screenshots/manifest.

## 3. Validation

- [x] 3.1 Run `pnpm typecheck`, `pnpm lint`, `pnpm test:unit`, `pnpm knip`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- [x] 3.2 Run `openspec validate add-e2e-ipc-bridge --strict` with CLI 1.6.0, then archive the change and sync specs.
- [ ] 3.3 Confirm CI is green, merge, and clean up the worktree and branch.
