## ADDED Requirements

### Requirement: Folder open and file reveal commands

The backend SHALL expose two commands for reaching the OS file manager:

- `open_folder(path)` opens the given folder in the OS file manager.
- `reveal_path(path)` opens the containing folder with the given file
  selected.

Both commands SHALL reject an empty or non-existent path with a typed
`not_found` error before any desktop call: `open.folder_failed` for
`open_folder` and `open.reveal_failed` for `reveal_path`, with the path
in `message`. On Linux both commands SHALL use the asynchronous zbus API for
`org.freedesktop.FileManager1` (`ShowFolders` for a folder, `ShowItems`
for a file) so the call runs on the Tauri tokio runtime without blocking; when no
D-Bus file manager answers, `open_folder` SHALL fall back to opening the path
through the opener plugin on a blocking thread, and `reveal_path` SHALL fall
back to opening the file's parent folder that way. On other platforms the opener
plugin handles both commands on a blocking thread. A failed desktop call SHALL
fail with an `internal` error carrying the same code and the raw detail in
`message`.

#### Scenario: open_folder opens the folder itself

- GIVEN the folder `/home/user/.local/share/ruvox/logs` exists
- WHEN the frontend invokes `open_folder` with that path
- THEN the Linux call is `FileManager1.ShowFolders` with the folder's
  `file://` URI, and the file manager shows the folder contents

#### Scenario: reveal_path selects the file

- GIVEN the report file `/home/user/.local/share/ruvox/bug-reports/report.txt`
  exists
- WHEN the frontend invokes `reveal_path` with that path
- THEN the Linux call is `FileManager1.ShowItems` with the file's
  `file://` URI, and the file manager shows the parent folder with the file
  selected

#### Scenario: A missing path is a typed not-found error

- GIVEN the path `/home/user/.local/share/ruvox/history.json` does not exist
- WHEN the frontend invokes `open_folder` with that path
- THEN the invoke rejects with `{ "type": "not_found", "code":
  "open.folder_failed", "message": "..." }` and no file-manager call is made

#### Scenario: A failing D-Bus file manager falls back to the opener

- GIVEN no D-Bus service answers `org.freedesktop.FileManager1`
- WHEN the frontend invokes `open_folder` with an existing folder
- THEN the opener plugin opens the folder on a blocking thread instead

#### Scenario: Unsupported desktop call reports the failure

- GIVEN the folder exists but neither the D-Bus call nor the opener can open it
- WHEN the frontend invokes `open_folder`
- THEN the invoke rejects with `type: "internal"` and code `open.folder_failed`
