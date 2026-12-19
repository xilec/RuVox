## ADDED Requirements

### Requirement: Media keys setting

Settings SHALL expose a checkbox labelled "Управление воспроизведением с кнопок гарнитуры" that is checked by default. Toggling it SHALL call
`update_config` with `media_keys_enabled` and SHALL show no platform-specific
control on systems without a supported media service. The user guide SHALL
document the setting in the playback section.

#### Scenario: Toggle visible and checked by default

- GIVEN a fresh configuration
- WHEN the user opens Settings
- THEN the media-keys checkbox is present and checked

#### Scenario: Unchecking the toggle persists the choice

- GIVEN the media-keys checkbox is checked
- WHEN the user unchecks it and saves
- THEN `update_config` receives `media_keys_enabled: false`
