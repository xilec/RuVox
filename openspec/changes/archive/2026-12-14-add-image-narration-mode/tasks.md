## 1. Lock the regression (red before the fix)

- [x] 1.1 Add a golden pipeline fixture in `src-tauri/tests/fixtures/pipeline/` with the exact Habr-shaped image line from `Толкиен.md` (double spaces in alt and title) and a link with the same doubled-space title; the expected output must not contain the address.
- [x] 1.2 Add a unit test in `tts-normalize/src/pipeline/tests.rs` that feeds the exact source line and asserts the URL and title are absent from the output.
- [x] 1.3 Run the new test and record the failing output (URL leaked) before changing any pipeline code.

## 2. Marker stripper handles inner replacements

- [x] 2.1 Add a `TrackedText` read-only helper returning the sub-ranges of a removal range that are not covered by committed replacements.
- [x] 2.2 Use the helper in `strip_markdown_markers` (and keep the glued-prefix space logic) so the non-replaced parts are removed and the inner replacement stays in place.
- [x] 2.3 Re-run the regression test (green) and the full `tts-normalize` test suite; check the plain-link doubled-space case too.

## 3. Image narration modes in the pipeline

- [x] 3.1 Add `ImageMode` (`Skip`, `Describe`, `DescribeLink`) with `from_config`/`as_config_str` in `tts-normalize/src/pipeline/normalizers/images.rs`, mirroring `CodeBlockMode`.
- [x] 3.2 Implement the image pass: parse `![alt](dest "title")`, drop the title, keep the alt live, insert the marker phrase, keep the destination live for `describe_link`, handle the glued prefix and an empty alt; `skip` produces nothing (a space when glued).
- [x] 3.3 Wire the pipeline field/setter (`set_image_mode`) and replace the current `strip_markdown_markers(re_md_image())` call in `process_markdown_tracked`.
- [x] 3.4 Add unit tests for all three modes, empty alt, title with doubled spaces, an image glued to a word, and a URL with a title; add golden fixtures.
- [x] 3.5 Run `cargo test --manifest-path tts-normalize/Cargo.toml`.

## 4. Config field

- [x] 4.1 Add `image_mode` to `UIConfig` and `UIConfigPatch` in `src-tauri/src/storage/schema.rs` with the `describe` default and canonicalization (`skip | describe | describe_link`; unknown → `describe`).
- [x] 4.2 Add storage tests: older config without the key, round-trip, unknown value fallback, partial patch.
- [x] 4.3 Run `cargo test --manifest-path src-tauri/Cargo.toml` for the storage module.

## 5. Live application and snapshot

- [x] 5.1 In `src-tauri/src/commands/mod.rs`, apply `image_mode` to the shared pipeline in `update_config` together with `code_block_mode`/`english_reading`.
- [x] 5.2 In `src-tauri/src/commands/synthesis.rs`, capture the applied mode and write `image_mode` to the generation snapshot.
- [x] 5.3 Add tests: `preview_normalize` follows an `image_mode` patch without restart; the snapshot records the applied mode.
- [x] 5.4 Run the `src-tauri` test suite in the project environment.

## 6. Settings UI

- [x] 6.1 Add `image_mode` to `src/lib/tauri.ts` types and to the RU/EN locale files (`src/i18n/ru.ts`, `src/i18n/en.ts`).
- [x] 6.2 Add the «Озвучка картинок» `SegmentedControl` with the hint to the «Чтение текста» section in `src/dialogs/SettingsSections.tsx`; wire form values, reset and the submitted patch in `src/dialogs/Settings.tsx`.
- [x] 6.3 Add the row and its synonyms to the settings search index in `src/lib/settingsSections.ts`.
- [x] 6.4 Add/update component tests (`Settings.test.tsx`, `Settings.sections.test.tsx`, `SettingsSections` tests) for initialization, save patch and search hit.

## 7. Recording parameters dialog

- [x] 7.1 Add `image_mode` to the frontend generation snapshot type and render the localized mode row in `src/dialogs/GenerationParamsDialog.tsx`.
- [x] 7.2 Add the dialog test for a snapshot with `image_mode` and for an old snapshot without it.

## 8. Documentation

- [x] 8.1 Add the control to the settings ASCII mockup and the prose in `docs/user-guide.md` (≤80 columns).
- [x] 8.2 Add a 1–2-line `[Unreleased]` note to `CHANGELOG.md` covering the new setting and the URL-leak fix.

## 9. Validation

- [x] 9.1 `nix develop -c just test` (Rust + TS + Python) is green.
- [x] 9.2 Static checks are clean (fmt, clippy, eslint, knip, typecheck, ruff; `cargo deny` skipped: sandbox advisory-DB lock, no dependency changes).
- [x] 9.3 `pnpm typecheck` and `pnpm test:unit` are green.
- [x] 9.4 `pnpm dlx @fission-ai/openspec@1.6.0 validate add-image-narration-mode --strict` passes.
- [ ] 9.5 Manual pass: run the app, switch the three modes, preview an image document, check the recording-parameters row; confirm the old audio is unchanged.
- [x] 9.6 Archive the change (sync the delta specs, move it to `archive/`) and commit the implementation + archive.
