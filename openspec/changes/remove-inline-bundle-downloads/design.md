## Context

The Settings dialog currently renders availability captions and download buttons for Silero Native, TeraTTSv2 and GigaEdge directly under the engine selector (`SettingsSections.tsx`). Availability comes from `get_available_engines`; the buttons call `download_*_bundle` from `Settings.tsx` and follow `bundle_download_*` events. The same operations are already available in the nested «Модели и голоса» dialog (`ModelAssets.tsx`), and the first-run `BundlePrompt` has its own download path.

## Goals / Non-Goals

**Goals:**
- Keep the engine section limited to engine choice, voice, sample rate and the models-dialog entry point.
- Leave unavailable options disabled, with no inline captions or actions.
- Remove frontend code that becomes dead: inline downloaders, inline progress state and the Settings-level bundle event subscription.

**Non-Goals:**
- Changing availability probing, reason payloads, or backend commands.
- Removing the first-run prompt, the model inventory dialog, or their progress handling.
- Changing docs other than the user-guide mockup of the settings engine section.

## Decisions

- **Delete the inline rendering rather than hide it behind a flag.** The model inventory is the single place for bundle lifecycle actions; keeping a second code path would preserve the duplication that produced the overlapping-caption bug. Alternative considered: a «show advanced» toggle — rejected because it keeps the same actions in two places without reducing code.
- **Keep `get_available_engines` in Settings.** It still drives disabled options and voice lists, so removing it would be a separate change.
- **Remove only Settings-level bundle progress handling.** `BundlePrompt` and `ModelAssets` subscribe to the same events independently; their behavior is unchanged.
- **Delete unused i18n keys and props.** `settings.engine.reason_*`, the bundle download button labels used only by the inline rows, and the `onDownloadBundle`/`bundleDownload` props are removed together with their consumers so no dead API remains.

## Risks / Trade-offs

- [Users may not notice the «Открыть» entry point] → the button stays in the same engine section, above the selector, and the user guide mockup shows the new layout.
- [Tests still assert the old inline buttons] → update Settings tests to assert absence of captions/buttons and presence of the models entry point; keep model-inventory tests unchanged.
- [Stale spec scenarios keep requiring inline download] → modify the `ui` requirement via the OpenSpec delta and archive it with the implementation.

## Migration Plan

No data or API migration. Ship with the UI change and the synced UI spec in the same PR. Rollback is a revert of the frontend change and the archived spec sync.

## Open Questions

None.
