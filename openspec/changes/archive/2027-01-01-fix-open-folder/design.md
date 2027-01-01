## Context

Settings used `revealItemInDir` from `@tauri-apps/plugin-opener` for both
«Открыть папку» buttons and `UnreadableReportCard` used it for «Показать
файл». That plugin command runs `crate::reveal_items_in_dir` synchronously
inside an async Tauri command and on Linux opens a blocking zbus connection.
Because our `zbus` uses the `tokio` feature, zbus' `block_on` helper builds a
second runtime and panics when called from the Tauri tokio runtime; the panic
happens before the command replies, so the UI shows nothing. The plugin's own
fallback (`reveal_with_open_uri_portal`) also mis-names the portal service, so
it would not recover either.

Independently, the Settings data-folder button passed
`${cacheDir}/history.json`; a fresh profile has no `history.json` yet, so the
plugin canonicalization failed with `ENOENT` and the user only saw the failure
notification.

On the desktop, the D-Bus `FileManager1` interface is the standard way to open
a folder (`ShowFolders`) and reveal items (`ShowItems`); measured against
Dolphin: `ShowFolders([file:///<dir>])` opens the folder itself, while
`ShowItems([file:///<dir>])` opens the parent with the directory selected, and
`ShowItems([file:///<file>])` opens the parent with the file selected.

## Goals / Non-Goals

**Goals**

- Both Settings folder buttons open the folder itself, on every supported OS.
- «Показать файл» opens the containing folder with the report file selected.
- No blocking D-Bus call on the tokio runtime.
- A missing path yields a typed, localized error instead of a silent no-op.
- No new crates, features or capability permissions.

**Non-Goals**

- Removing the opener plugin or changing `openUrl`.
- Launching a file manager binary ourselves.
- Changing the log-directory command or the folder row layout.

## Decisions

### D1. Dedicated async commands over the opener plugin

`open_folder` and `reveal_path` live in a new `commands/open_path.rs` module
like the existing `export.rs` / `import.rs` domain seams and are registered in
`invoke_handler!`. On Linux they use the asynchronous zbus proxy for
`org.freedesktop.FileManager1` (`#[zbus::proxy(..., gen_blocking = false)]`,
`ShowFolders` / `ShowItems`), which awaits on the Tauri tokio runtime without
spawning a nested one.

Rejected: calling the plugin's blocking `reveal_item_in_dir` from
`tauri::async_runtime::spawn_blocking`. It moves the panic to a blocking thread,
but zbus' `block_on` still creates a nested runtime or fails, and the plugin's
portal fallback is broken anyway. Rejected: invoking `xdg-open` / `gio` /
`kde-open` directly. The opener plugin already owns that launcher chain and
`xdg-open` reports `no method available` in stripped environments.

### D2. Open the directory, never a marker file

The cache/data button passes `cacheDir` itself to `open_folder`. `history.json`
is not guaranteed to exist (fresh profile) and passing a file to a reveal call
selects the file in the parent instead of opening the data directory, which is
what the user asked for. The logs button already passed the directory.

### D3. Validate the path before the desktop call

Both commands check the path on a blocking thread and return
`CommandError::not_found` with `open.folder_failed` or `open.reveal_failed`
before touching D-Bus or the opener. This turns a stale path into a typed error
the frontend localizes, instead of a file-manager error or an OS-level
`open_path` metadata failure.

### D4. Fallbacks keep the user moving

When the D-Bus file manager is absent or fails, `open_folder` falls back to the
opener plugin's `open_path` on a blocking thread; `reveal_path` falls back to
opening the containing folder the same way, because the plugin's reveal helper
cannot be called safely from the tokio runtime on Linux. On non-Linux targets
the opener plugin handles both calls on a blocking thread.

## Risks / Trade-offs

- [No FileManager1 service] A desktop without a FileManager1 implementation
  falls back to `open_path`, which can only open the folder, not select the
  file; the reveal degrades to opening the containing folder.
- [D-Bus proxy availability] `org.freedesktop.FileManager1` is the standard
  interface (Dolphin, Nautilus, Thunar, Nemo); a file manager without it is
  covered by the opener fallback.
- [Message text] The `open.*` codes always have a localization entry, so the
  generic error title is not shown; unknown-code fallback still uses
  `message`.
