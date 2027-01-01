# Delta: ui

## MODIFIED Requirements

### Requirement: Brand mark and accent discipline

The system SHALL display the brand logo (`IconAppLogo` from `src/components/icons.tsx`, same geometry as `src-tauri/icons/source.svg`) as the first element of the Player, to the left of the Play button, at 48 px, colored via `var(--ruvox-brand)` (violet `#9d4edd`).

Blue MUST be reserved for interactive affordances (buttons, sliders, links); the violet brand color MUST NOT be used on clickable elements. The `--ruvox-brand` token MUST stay in sync with `src-tauri/icons/source.svg`.

The application title and window icon SHALL be set by `tauri.conf.json` (`windows[0].title = "RuVox"`) and `window.set_icon(...)` in `src-tauri/src/lib.rs::run`.

When `RUVOX_VARIANT` is set to a non-empty variant name, the main window title SHALL be `RuVox — <variant>` (or `RuVox — <variant> · <context>` when `RUVOX_VARIANT_CONTEXT` is set), with the variant sanitised to `[A-Za-z0-9._-]` (at most 40 characters) and the context to `[A-Za-z0-9._/-]` (at most 60 characters). The tray tooltip SHALL append ` [<variant>]`. A normal run (the variables are unset) SHALL keep the configured `RuVox` title.

#### Scenario: Logo renders as brand, not action

- GIVEN the main window is displayed
- WHEN the user looks at the header
- THEN the leftmost element is the violet 48 px logo, and it carries no click handler

#### Scenario: Dev variant marks the window title

- GIVEN the app started with `RUVOX_VARIANT=demo` and `RUVOX_VARIANT_CONTEXT=feat/dev-run-variants`
- WHEN the main window is displayed
- THEN the window title is `RuVox — demo · feat/dev-run-variants`
