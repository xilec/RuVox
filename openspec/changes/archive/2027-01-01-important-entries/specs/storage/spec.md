## ADDED Requirements

### Requirement: Persisted important flag

`TextEntry` SHALL persist `important: bool`, defaulting to `false` when the key
is absent, so histories written before the flag existed keep parsing. The value
SHALL survive a save/load round-trip and SHALL NOT be rewritten by status
changes or regeneration.

`UIConfig` SHALL persist `important_entries_on_top: bool`, defaulting to `true`
for a fresh config and for a config that has no such key. The value SHALL
survive a config round-trip.

#### Scenario: Entry missing the flag defaults to false

- GIVEN a `history.json` entry without the `important` key
- WHEN the history is loaded
- THEN the entry parses with `important: false`

#### Scenario: Important flag survives a round-trip

- GIVEN an entry with `important: true`
- WHEN the history is saved and loaded again
- THEN the loaded entry still has `important: true`

#### Scenario: Legacy config adopts the enabled default

- GIVEN `config.json` contains no `important_entries_on_top` key
- WHEN the configuration is loaded
- THEN `important_entries_on_top` is `true`

#### Scenario: Disabled value survives a config round-trip

- GIVEN a config with `important_entries_on_top: false`
- WHEN it is saved and loaded again
- THEN `important_entries_on_top` is still `false`
