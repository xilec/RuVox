## 1. Backend commands

- [x] 1.1 Add `src-tauri/src/commands/open_path.rs` with `open_folder` and
  `reveal_path`: path validation, async FileManager1 proxy on Linux, opener
  fallback on a blocking thread, errors `open.folder_failed` /
  `open.reveal_failed`.
- [x] 1.2 Register the module seam and re-exports in `commands/mod.rs`, add
  both commands to `invoke_handler!`, update the `get_cache_dir` /
  `get_log_dir` doc comments.
- [x] 1.3 Unit tests: URI encoding, empty/missing path wire errors, existing
  file and directory acceptance, IPC registration test for a missing path.

## 2. Frontend

- [x] 2.1 Add `openFolder` / `revealPath` to `src/lib/tauri.ts`.
- [x] 2.2 Settings: call `commands.openFolder(cacheDir)` and
  `commands.openFolder(logDir)`, drop the opener import.
- [x] 2.3 `UnreadableReportCard`: call `commands.revealPath(path)` for
  «Показать файл».
- [x] 2.4 Add `errors.open.folder_failed` / `errors.open.reveal_failed` to RU
  and EN catalogs.
- [x] 2.5 Update `Settings.sections.test.tsx`, `Settings.test.tsx` and
  `PreviewDialog.test.tsx`: mock the new commands, assert the folder path and
  the localized failure notification.

## 3. Docs and spec

- [x] 3.1 OpenSpec deltas for `ipc-commands`, `logging`, `ui` and
  `preview-dialog`.
- [x] 3.2 `CHANGELOG.md` `[Unreleased]` Fixed note.

## 4. Validation

- [x] 4.1 `pnpm typecheck` and `pnpm test:unit` green.
- [x] 4.2 `cargo fmt --all -- --check`, clippy `--all-targets --no-deps -D
  warnings` clean, `cargo test --lib commands::open_path` green.
- [x] 4.3 Live check in a dev variant: both Settings folder buttons open the
  data and logs folders in Dolphin, no panic in the logs; «Показать файл»
  selects the report file.
- [x] 4.4 Archive the change and sync the delta specs into `openspec/specs/`.
