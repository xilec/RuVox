## ADDED Requirements

### Requirement: Important entries setting

Settings SHALL expose a switch labelled «Показывать важные записи в начале
списка» in the «Интерфейс» section, checked by default. Toggling it SHALL call
`update_config` with `important_entries_on_top`, and the queue SHALL reflect the
saved value without a reload. The user guide SHALL document the star, the
context-menu item, the top block and the setting.

#### Scenario: Switch visible and checked by default

- GIVEN a fresh configuration
- WHEN the user opens Settings in the «Интерфейс» section
- THEN the important-on-top switch is present and checked

#### Scenario: Unchecking the switch persists the choice

- GIVEN the important-on-top switch is checked
- WHEN the user unchecks it and saves
- THEN `update_config` receives `important_entries_on_top: false`
