## 1. OpenSpec

- [x] 1.1 Proposal, design and deltas for `text-import`, `storage`, `ipc-commands`, `text-display`, `viewer-copy-actions`, `ui`.

## 2. Backend

- [x] 2.1 Add `ImportAssetMode`, asset fields on `TextEntry`, `import_asset_mode` config (default hardlink) and canonicalization.
- [x] 2.2 Prepare a per-entry asset folder with source snapshot, manifest and hardlink/copy/absolute modes during `ingest_text`; clean it up on entry deletion.
- [x] 2.3 Replace `read_local_image` with entry-id-based resolution (manifest or guarded absolute path), MIME sniffing and size cap; localize error codes.
- [x] 2.4 Rust tests: modes, hardlink fallback, manifest read, traversal/symlink escape, legacy deserialization, config canonicalization.

## 3. Frontend

- [x] 3.1 Extend IPC types/wrappers with asset fields and `readLocalImage(id, url)`.
- [x] 3.2 Carry the imported file path through `ImportSource` → `AddAction` → preview dialog → `doAddEntry` (files only).
- [x] 3.3 Add `localImages.ts` and wire image rewriting into `TextViewer` rendered modes; preserve authored URL in the context menu.
- [x] 3.4 Settings: import-mode control (default hardlink) with hint, RU/EN labels and config save/reset.
- [x] 3.5 Entry parameters: show asset mode and hardlink fallback count.
- [x] 3.6 Frontend tests for import plumbing, image rewriting, settings and parameters.

## 4. Verification

- [x] 4.1 Run `pnpm typecheck`, `pnpm test:unit`, Rust tests and OpenSpec `validate --strict`.
- [x] 4.2 Repair the Africa article entry: create its asset folder with hardlinks (copy fallback), manifest and asset fields.
- [x] 4.3 Update `docs/user-guide.md` and `CHANGELOG.md` [Unreleased].
