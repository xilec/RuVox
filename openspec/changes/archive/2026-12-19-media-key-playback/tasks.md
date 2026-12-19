## 1. Configuration and command plumbing

- [x] 1.1 Add `media_keys_enabled` to `UIConfig` (default true), `UIConfigPatch`, and the exhaustive patch test.
- [x] 1.2 Mirror the field in `src/lib/tauri.ts` and the Settings form defaults/payload.
- [x] 1.3 Apply the flag at runtime in `update_config` (start/stop registration) and keep unrelated patches neutral.

## 2. Media controls core

- [x] 2.1 Create `src-tauri/src/media_controls/` with a pure snapshot/metadata layer and unit tests (title fallback, microseconds, track id, status).
- [x] 2.2 Implement the Linux MPRIS backend with `zbus` (root + player interfaces, metadata/status properties, Play/Pause/PlayPause/Stop).
- [x] 2.3 Implement the Windows SMTC backend with `windows` 0.62.2 (`GetForWindow`, ButtonPressed, metadata/status/timeline), cfg-gated.
- [x] 2.4 Wire a single media task into setup and shutdown; snapshot the player every 250 ms and publish only changes.
- [x] 2.5 Add Linux and Windows dependencies to `src-tauri/Cargo.toml` and refresh `Cargo.lock`.

## 3. UI and documentation

- [x] 3.1 Add the Settings toggle, its search metadata and ru/en labels.
- [x] 3.2 Update `docs/user-guide.md` with the media-keys section and a schematic mockup.
- [x] 3.3 Add a `[Unreleased]` entry to `CHANGELOG.md`.

## 4. Validation

- [x] 4.1 `cargo fmt --check` and `cargo clippy -- -D warnings` clean for the app crate.
- [x] 4.2 `cargo test --manifest-path src-tauri/Cargo.toml`, `pnpm typecheck` and `pnpm test:unit` green.
- [x] 4.3 `openspec validate --specs --strict` green.
- [x] 4.4 Reviewer pass with the accepted DeepSeek model; fold findings into the branch.
- [ ] 4.5 Manual pass from `manual-checklist.md` (Linux D-Bus + Windows SMTC) — release-time gate, not runnable in the dev container.
- [x] 4.6 Archive the change and sync the delta specs.
