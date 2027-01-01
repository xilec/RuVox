## Why

The two «Открыть папку» buttons in Settings do nothing in a Linux build, and
the file-reveal action of the bug-report card hits the same path. Both called
`revealItemInDir` from `@tauri-apps/plugin-opener`, whose async command runs a
blocking D-Bus connection (`zbus::blocking::Connection::session()`) on the
Tauri tokio runtime. Our `zbus` is built with the `tokio` feature for MPRIS, so
the blocking call panics with `Cannot start a runtime from within a runtime`;
the invoke never resolves and the failure is silent in the UI.

The Settings data-folder button had a second defect of its own: it pointed the
file manager at `${cacheDir}/history.json`, which does not exist in a fresh
profile, so the canonicalize step failed with `ENOENT` and only a red
notification appeared even where the platform call worked.

## What Changes

- New backend commands `open_folder(path)` and `reveal_path(path)`
  (`src-tauri/src/commands/open_path.rs`), registered in `invoke_handler!`.
  Both reject a missing or empty path with a typed `not_found` error
  (`open.folder_failed` / `open.reveal_failed`).
- On Linux both commands call `org.freedesktop.FileManager1` through the
  asynchronous zbus API (`ShowFolders` for `open_folder`, `ShowItems` for
  `reveal_path`), so the call runs inside the Tauri runtime without blocking; a
  failing or absent file manager falls back to the opener plugin on a blocking
  thread (`open_path` for a folder, the parent folder for a reveal). Other
  platforms keep the opener plugin (`open_path` / `reveal_item_in_dir`).
- Settings calls `commands.openFolder(cacheDir)` for the data folder (the
  directory itself, never a file inside it) and `commands.openFolder(logDir)`
  for the log directory.
- The unreadable-text report card's «Показать файл» action calls
  `commands.revealPath(path)` instead of `revealItemInDir`.
- Two new localization keys, `errors.open.folder_failed` and
  `errors.open.reveal_failed`, so the fallback message is localized even if a
  raw message is absent.
- No change to the opener plugin dependency or the capability surface.

## Non-goals

- Replacing or removing the opener plugin: `openUrl` is still used by the
  preview dialog and the bug-report card.
- Picking a file manager process directly (`xdg-open`, `gio`, `kde-open`):
  the opener plugin already owns that launcher chain and the D-Bus interface is
  the primary path.
- Changing the log-directory command (`get_log_dir`) or the folder buttons'
  labels and placement.
- Opening a folder from any other screen.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `ipc-commands`: new `open_folder` / `reveal_path` commands, their Linux
  FileManager1 path and the typed errors.
- `logging`: the Settings log-folder button opens the directory through
  `open_folder`.
- `ui`: both Settings «Открыть папку» buttons open the directory itself
  through `open_folder`.
- `preview-dialog`: the report card's reveal action uses `reveal_path`.

## Impact

- `src-tauri/src/commands/open_path.rs` — new command module with unit and
  IPC tests.
- `src-tauri/src/commands/mod.rs`, `src-tauri/src/lib.rs` — module seam,
  re-exports, registration, doc comments.
- `src/lib/tauri.ts` — `openFolder` / `revealPath` bindings.
- `src/dialogs/Settings.tsx`, `src/dialogs/UnreadableReportCard.tsx` — call
  the new commands instead of `revealItemInDir`.
- `src/i18n/ru.ts`, `src/i18n/en.ts` — two new error keys.
- Frontend tests: `Settings.sections.test.tsx`, `Settings.test.tsx`,
  `PreviewDialog.test.tsx`.
- `CHANGELOG.md` — `[Unreleased]` Fixed note.
