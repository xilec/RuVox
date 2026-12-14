## Why

The engine section of Settings keeps a download caption and button under the selector for every engine whose model bundle is missing or unusable. Users who need only one engine see permanent prompts for the others, even though bundle management already has a dedicated «Модели и голоса» dialog reachable from the same section. Removing the inline actions keeps the main settings form short and leaves one place for model installation, updates and deletion.

## What Changes

- Remove the per-engine availability captions and inline download buttons from the Settings engine section.
- Remove the inline download progress view and its event subscription from Settings; the first-run bundle prompt and the model inventory keep their own progress handling.
- Disable unavailable engine options as before; the «Модели и голоса» entry point remains the only route to bundle installation in Settings.
- Update the UI spec, the user guide mockup for the settings engine section, and the affected frontend tests.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui`: the Settings dialog no longer shows availability reasons or download actions for bundle engines; option disabling and the model-inventory entry point remain.

## Non-goals

- Changing engine availability probing, the typed reason payload, or the bundle download commands.
- Removing the first-run bundle prompt or the «Модели и голоса» dialog.
- Changing which engines are selectable or how a saved unavailable engine is coerced.

## Impact

- `src/dialogs/Settings.tsx`, `src/dialogs/SettingsSections.tsx`, `src/lib/settingsSections.ts`, the RU/EN catalogs and the Settings tests.
- `openspec/specs/ui/spec.md` scenarios that require inline bundle download, `docs/user-guide.md` mockup of the settings engine section.
- Bundle download progress events stay in use by `BundlePrompt` and `ModelAssets`.
