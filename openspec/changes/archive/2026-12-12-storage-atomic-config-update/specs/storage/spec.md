# Delta: storage

## ADDED Requirements

### Requirement: Serialized Config Updates

The storage service SHALL provide a config update operation that takes a
mutation closure over the current `UIConfig` and performs the whole
read-modify-write cycle - load `config.json`, apply the mutation, persist
atomically - under a single config write lock. The load and the persist of one
update SHALL NOT be separated by a release of that lock.

Two concurrent updates SHALL be serialized: the second one SHALL start from the
state the first one persisted, and neither SHALL write a file image built
before the other's update. The operation SHALL return the configuration it
persisted, including fields a concurrent writer already changed.

A whole-config save SHALL take the same lock, so it cannot interleave with an
update cycle. Callers that derive the new config from the stored one (the
`update_config` IPC command with its patch, `set_speed` with `speech_rate`)
SHALL use this operation instead of a `load_config` + `save_config` pair.

#### Scenario: concurrent patches of distinct fields both persist

- GIVEN a stored config and two writers patching different fields
- WHEN both updates run concurrently
- THEN both patches are present in `config.json` after both return, and the file carries no snapshot older than the last completed update

#### Scenario: a later update starts from an earlier in-flight update

- GIVEN a writer inside its update cycle, its mutation applied but not yet persisted
- WHEN a second update for another field runs meanwhile
- THEN the second update runs after the first persisted, its mutation sees the first writer's change, and the returned config carries both fields

#### Scenario: a bare save does not interleave with an update cycle

- GIVEN a writer inside its update cycle
- WHEN a whole-config save runs meanwhile
- THEN the save completes either before or after the cycle, never between its load and its persist

#### Scenario: an update that cannot persist surfaces the error

- GIVEN a config path that cannot be written
- WHEN an update runs
- THEN the operation returns an error and no partial file replaces the previous `config.json`
