## ADDED Requirements

### Requirement: Typed bridge arguments

The test-only bridge SHALL validate command arguments by their declared JSON
type instead of coercing malformed values. A missing or `null` boolean argument
SHALL be `false`; a present non-boolean value MUST fail with a typed
`bridge.invalid_argument` `CommandError` naming the argument, and the command
MUST NOT run. Commands that accept an alias SHALL accept both documented wire
names (`displayMode` and `display_mode`) and reject neither silently.

#### Scenario: Wrong boolean type is rejected

- **GIVEN** the bridge is enabled
- **WHEN** the runner POSTs `add_text_entry` with a string `playWhenReady`
- **THEN** the response is `bridge.invalid_argument` naming `playWhenReady` and no entry is created

#### Scenario: Missing and null booleans default to false

- **GIVEN** the bridge is enabled
- **WHEN** the runner sends `add_text_entry` without `playWhenReady` and again with `null`
- **THEN** both calls reach the real command with `playWhenReady = false`

#### Scenario: Display mode accepts both aliases

- **GIVEN** the bridge is enabled and an entry exists
- **WHEN** the runner sends `set_entry_display_mode` with `display_mode: "plain"` (and separately `displayMode`)
- **THEN** the real command persists the mode and the entry reports it

## MODIFIED Requirements

### Requirement: E2E artifacts

The E2E runner SHALL capture a screenshot for each scenario step and write a
`manifest.json` containing the scenario and step titles/descriptions, commit,
timestamp, browser, viewport, step results, screenshot names and screenshot
sha256 hashes. The gallery SHALL validate every referenced screenshot as a plain
file name that exists in the scenario directory with a matching sha256, and MUST
fail when a caption, screenshot, name or hash is missing/mismatched. The gallery
SHALL generate both a browsable HTML index and a compact Markdown index
(`llm.md`) from the validated manifests. Screenshots SHALL be diagnostic
artifacts for human review; the runner MUST NOT gate a scenario on pixel
equality.

#### Scenario: Step artifacts are complete

- **GIVEN** a scenario with three steps
- **WHEN** the scenario finishes
- **THEN** `manifest.json` lists all three steps with captions and each
  referenced PNG exists with a matching sha256

#### Scenario: Gallery fails on missing captions

- **GIVEN** a manifest without a scenario title/description or with a step
  without a description
- **WHEN** the gallery renders that artifact root
- **THEN** it fails with a validation error naming the missing caption and does
  not produce a partial gallery

#### Scenario: Gallery fails on tampered screenshots

- **GIVEN** a valid gallery artifact root
- **WHEN** a step screenshot is modified or removed
- **THEN** the gallery fails the sha256/existence validation instead of
  rendering the broken evidence

#### Scenario: Both gallery indexes are generated

- **GIVEN** a valid artifact root
- **WHEN** `renderGallery({ root })` runs
- **THEN** it returns the scenario count and writes `index.html` and `llm.md`
  containing the scenario captions, step captions and screenshot paths
