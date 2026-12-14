## Why

A Markdown image's address is read aloud today when the image's alt or title ends
with a run of two or more spaces (the shape Habr exports produce): the whitespace
pass collapses the run into a protected replacement, and the Markdown stripper
then skips the whole `](url "title")` range as overlapping, so the listener hears
the full URL instead of just the description. Users also have no say in what an
image sounds like: the fixed "alt only" behavior is wrong for documents where an
image without a description should be skipped entirely, or where the address is
wanted on purpose.

## What Changes

- Add a global `image_mode` setting with three values:
  - `skip` — the image produces no speech;
  - `describe` — «Картинка с описанием: <alt>» for an image with alt text,
    «Картинка без описания» otherwise (default);
  - `describe_link` — the same phrase followed by «Ссылка: <url>», with the full
    address narrated by the existing URL normalizer.
- Markdown image handling in `tts-normalize` follows the mode; the image title is
  never spoken; the alt text stays editable by the later normalization phases
  (identifiers, English, numbers), and the URL stays editable in `describe_link`.
- Fix the Markdown marker stripper so a construct is removed even when its span
  contains an already-replaced inner fragment (the double-space collapse); a
  regression fixture pins the Habr-shaped line and a link with the same shape.
- Settings → «Чтение текста» gains «Озвучка картинок» with the three segments and
  a hint; the settings search indexes it.
- `UIConfig`/`UIConfigPatch` gain `image_mode` with canonicalization and the
  `describe` default; `update_config` applies it to the shared pipeline without a
  restart.
- The generation snapshot records the mode actually applied (`image_mode`) and
  the recording-parameters dialog shows it.
- Specs (`text-pipeline`, `ui`, `storage`, `ipc-commands`), the user guide and
  the changelog are updated.

Non-goals:

- HTML `<img>` alt extraction (HTML entries drop images at ingestion today);
- reference-style images (`![alt][label]`);
- per-entry overrides or a fourth mode;
- suppressing the italic caption that follows an image;
- changing link (`[text](url)`) narration.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `text-pipeline`: Markdown images are narrated according to `image_mode`, and
  the marker stripper removes a construct whose span contains an already-replaced
  fragment.
- `ui`: the Settings dialog gains the «Озвучка картинок» control and the search
  index covers it; the recording-parameters dialog shows the applied mode.
- `storage`: `UIConfig` gains `image_mode` (canonicalized, defaulted to
  `describe`) and the generation snapshot gains `image_mode`.
- `ipc-commands`: `update_config` applies `image_mode` live, and the generation
  snapshot carries `image_mode`.

## Impact

- `tts-normalize/src/pipeline/` — image pass, marker-stripper overlap handling,
  tests; `src-tauri/tests/fixtures/pipeline/` — regression fixture.
- `src-tauri/src/storage/schema.rs`, `src-tauri/src/commands/mod.rs`,
  `src-tauri/src/commands/synthesis.rs` — config field, live application and
  snapshot.
- `src/dialogs/Settings.tsx`, `src/dialogs/SettingsSections.tsx`,
  `src/dialogs/GenerationParamsDialog.tsx`, `src/lib/settingsSections.ts`,
  `src/lib/tauri.ts`, `src/i18n/{ru,en}.ts` — UI, types, labels, search.
- `openspec/specs/{text-pipeline,ui,storage,ipc-commands}/spec.md`,
  `docs/user-guide.md`, `CHANGELOG.md`.
- No new dependencies.
