## 1. Remove the inline bundle UI

- [x] 1.1 Remove the availability captions and download buttons from the engine section in `src/dialogs/SettingsSections.tsx` and drop the now-unused props from `SettingsSectionsProps`.
- [x] 1.2 Remove `BUNDLE_DOWNLOADERS`, `handleDownloadBundle`, the inline progress state and the Settings-level `bundle_download_*` subscription from `src/dialogs/Settings.tsx`; keep `refreshAvailability` and the models-dialog entry point.
- [x] 1.3 Delete the unused bundle row definitions and reason keys from `src/lib/settingsSections.ts` and the RU/EN catalogs.

## 2. Docs and tests

- [x] 2.1 Update the settings engine-section mockup in `docs/user-guide.md` and add a short note that model download happens in «Модели и голоса».
- [x] 2.2 Update the Settings tests to assert that no availability caption or inline download button is rendered while unavailable options stay disabled and the models entry point remains; keep model-inventory and first-run prompt tests unchanged.
- [x] 2.3 Add a `[Unreleased]` note to `CHANGELOG.md` describing the shorter settings engine section.

## 3. Validation

- [x] 3.1 Run `pnpm typecheck`, `pnpm lint`, `pnpm test:unit` and `pnpm knip` in the dev shell.
- [x] 3.2 Verify the settings dialog in the agent browser with unavailable engines: options disabled, no captions or buttons, «Открыть» entry point present, and take a screenshot.
- [x] 3.3 Validate the OpenSpec change, then archive it with the delta spec sync.
