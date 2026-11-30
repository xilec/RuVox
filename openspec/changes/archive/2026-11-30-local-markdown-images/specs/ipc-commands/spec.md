## ADDED Requirements

### Requirement: Local image read command

The backend SHALL expose `read_local_image(id, url)`, taking an entry id and
the authored image URL — never a filesystem path from the webview. In
`hardlink`/`copy` mode the command SHALL read the image from the entry's asset
folder via its manifest; in `absolute` mode it SHALL resolve the URL against
the canonical directory of the stored source path, rejecting absolute,
`..` and prefix path components, symlink escapes and targets outside that
directory. Every mode SHALL sniff PNG/JPEG/GIF/WebP bytes, enforce a 20 MiB
cap and return a `data:<mime>;base64,<bytes>` URI. Failures SHALL use coded
`image.*` errors.

#### Scenario: Read from a manifest

- GIVEN an entry with an asset folder whose manifest maps `maps/map.png` to a stored PNG
- WHEN `read_local_image` is invoked with that entry id and URL
- THEN it returns a `data:image/png;base64,` URI with the stored file's bytes

#### Scenario: Absolute mode rejects traversal

- GIVEN an absolute-mode entry and URLs `../secret.png` and `/etc/passwd`
- WHEN each is passed to the command
- THEN each call fails with a coded `image.*` error and no bytes are returned

### Requirement: Entry creation accepts a source path

`add_text_entry` SHALL accept an optional `source_path` argument; the backend
SHALL use it with the configured import mode to prepare entry assets before
the entry is announced to the UI. Clipboard and URL callers SHALL pass null.

#### Scenario: Add an entry from a file path

- GIVEN an imported file path and decoded text
- WHEN the frontend invokes `add_text_entry` with that path
- THEN assets are prepared and the stored entry records the mode and source path
