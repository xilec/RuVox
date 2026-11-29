## Why

A Markdown article imported from a local file keeps `![...](maps/map_1914.png)` references, but the entry stores only the text: the webview resolves them against its own origin, so local maps and charts break. A bare absolute path to the source file fixes the symptom but breaks as soon as the user renames or moves that file, and cannot work uniformly on Windows.

## What Changes

- File imports create a per-entry folder under the app data root with a snapshot of the source text, its referenced image resources and a manifest mapping the document's relative URLs to stored files.
- Three import modes, chosen in Settings and fixed on the entry at import time: **hardlink** (default: link resource files, fall back to a byte copy when linking fails), **copy** (always byte copies), **absolute** (keep the current absolute-path behavior, no folder).
- A per-resource fallback is recorded in the manifest; the entry parameters dialog reports how many resources were copied instead of linked (hardlink mode only).
- A backend command resolves an image by entry id and the authored URL — from the manifest or, in absolute mode, from the guarded source directory — and returns a `data:` URI. The webview never supplies a filesystem path.
- The viewer replaces relative image sources in rendered Markdown/HTML with that URI, leaving remote/data/blob images untouched and preserving the authored URL for copy-address.
- Tests cover import modes, hardlink fallback, manifest reads, path containment, and viewer rewriting.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `text-import`: file imports carry the path and the configured import mode into ingestion.
- `storage`: entries carry the chosen mode, the source path and an optional per-entry asset folder; config gains the import-mode setting (default `hardlink`). Legacy records stay valid via serde defaults.
- `ipc-commands`: `read_local_image` takes an entry id and an authored URL, and resolves it through the entry's manifest or guarded source directory.
- `text-display`: local images in rendered views are resolved from entry assets.
- `viewer-copy-actions`: copying a resolved local image address yields the authored URL.
- `ui`: the import-mode setting and the entry-parameters resource summary.

## Impact

- Affected code: `src-tauri/src/storage/`, `src-tauri/src/commands/`, `src/lib/tauri.ts`, `src/lib/addFlow.ts`, `src/lib/importFlow.ts`, `src/components/AppShell.tsx`, `src/components/TextViewer.tsx`, `src/components/ViewerContextMenu.tsx`, `src/dialogs/Settings*.tsx`, `src/dialogs/GenerationParamsDialog.tsx`, a new `src/lib/localImages.ts`, RU/EN catalogs, user guide and CHANGELOG.
- No schema-version bump: all new fields have serde defaults.
- No new runtime dependency; `base64` and `image` are already in the app crate.

## Non-goals

- Watching source files for changes or re-importing them automatically.
- Symlinks and directory junctions: they need privileges on Windows or break when the target moves.
- Inlining image bytes into `original_text`.
- Healing entries created before this change; the affected article gets its assets prepared explicitly.
