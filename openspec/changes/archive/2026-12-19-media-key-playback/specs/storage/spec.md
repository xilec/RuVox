## ADDED Requirements

### Requirement: Persisted media keys setting

`UIConfig` SHALL persist `media_keys_enabled: bool`. Configs written before the
field existed SHALL deserialize with the value `true`. Persisting a config
without an explicit value SHALL write the field so the user's choice survives
the next launch.

#### Scenario: Legacy config adopts the enabled default

- GIVEN `config.json` contains no `media_keys_enabled` key
- WHEN the configuration is loaded
- THEN `media_keys_enabled` is `true`

#### Scenario: Disabled value survives a config round-trip

- GIVEN a config with `media_keys_enabled: false`
- WHEN it is saved and loaded again
- THEN `media_keys_enabled` is still `false`
