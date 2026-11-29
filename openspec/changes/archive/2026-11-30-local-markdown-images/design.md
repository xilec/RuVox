## Context

Local Markdown/HTML documents reference images by paths relative to the source file. The webview cannot resolve them (its origin is `tauri://localhost` / the dev URL), and its CSP permits only `data:`, `blob:`, `https:` and self — not `file:` or `asset:`. Earlier builds recorded no file path at all. An absolute path alone is fragile: renaming or moving the source breaks it, and symlinks/junctions either need Windows privileges or store a target path that breaks in the same way.

## Goals / Non-Goals

**Goals:**
- Make local images render for imported documents with three explicit trade-offs the user can choose: hardlink (default), copy, absolute path.
- Keep `original_text` untouched and avoid storing image bytes in history.
- Resolve everything in Rust; the webview only sends an entry id plus the authored URL.
- Report per-resource fallback in the entry parameters dialog.

**Non-Goals:**
- Directory symlinks/junctions and privilege-dependent schemes.
- Watching or re-reading source files after import.
- Changing narration: image URLs are already dropped by the pipeline.

## Decisions

1. **Per-entry asset folder.** `data/sources/<entry-id>/` holds a snapshot of the text and `manifest.json` (`authored URL → stored file, method, fallback flag`). Stored files are named `asset-N.<ext>`; the mapping is explicit, so `../` references and collisions need no path reconstruction. Deleting an entry removes its folder. Copies/hardlinks live inside app data, so the entry is independent of the original file in `copy`/`hardlink` modes.

2. **Modes are chosen in Settings and frozen per entry.** `UIConfig.import_asset_mode` defaults to `hardlink`; unknown values canonicalize to `hardlink`. `ingest_text` reads the current config, so the choice applies to new imports only. The entry stores `asset_mode`, `source_path` and `asset_dir`; changing the setting never rewrites existing entries.

3. **Hardlink is a best-effort optimization.** For each referenced image the backend tries `fs::hard_link` from the source file's directory into the asset folder; on any failure (`EXDEV`, unsupported FS, permissions) it copies the bytes and records `fallback: true` for that resource. A snapshot count is stored on the entry for the parameters dialog. Hardlinks are file-only and do not freeze content: an in-place edit of the source is visible in the entry, while an atomic save leaves the old inode intact. The default targets documents understood as read-only.

4. **Absolute mode keeps the source path and no folder.** The guarded resolver canonicalizes the source directory, rejects absolute/`..`/prefix components, requires containment and a supported image type, and caps size at 20 MiB. It exists for users who deliberately want live references, with the documented fragility.

5. **One guarded read command.** `read_local_image(id, url)` looks up the entry, then either reads the manifest file inside `sources/<id>/` (no path from the webview) or calls the absolute-mode resolver. Bytes are sniffed for MIME and returned as a `data:` URI, which the CSP already permits. The viewer applies it after each render, caches per session and restores authored `src` values on cleanup.

6. **Copy-address stays faithful.** Before replacing `src`, the viewer stores it in `data-orig-src`; the context menu prefers that attribute. «Copy image» keeps working with the rendered data URI.

## Risks / Trade-offs

- [Hardlink sees source edits] → Accepted for the default mode; documented in Settings and entry parameters; `copy` mode is the immutable alternative.
- [Hardlink fallback needs no privileges] → `fs::hard_link` on NTFS works without admin; every error falls back to copy, so Windows/exFAT/network shares keep working.
- [Per-entry folders consume space] → Hardlinks share bytes where possible; `copy` mode is opt-in; deletion removes the folder.
- [Asset folder lost while history survives] → Missing manifest leaves the original relative `src` (broken image); no silent failure of other entry features.
- [20 MiB per image] → Oversize files are rejected with a coded error and leave the authored URL unchanged.

## Migration Plan

Existing entries deserialize with `asset_mode: null` and no folder, keeping today's behavior. The Africa article is repaired by creating its asset folder (hardlink with copy fallback), writing the manifest and setting its fields. Rollback: clear the entry's asset fields; text and audio are unaffected.

## Open Questions

(none)
