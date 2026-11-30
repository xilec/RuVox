## ADDED Requirements

### Requirement: Import asset mode setting

Settings SHALL offer «Способ импорта ресурсов» with three values: hardlink
(default), copy and absolute paths. A short hint SHALL explain that hardlink
saves space but reflects in-place edits of the source file, copy creates an
independent snapshot, and absolute paths break when the source is moved. The
choice SHALL be sent through `update_config` and SHALL affect only future
imports.

#### Scenario: Choose copy mode

- GIVEN the Settings dialog is open
- WHEN the user selects «Копия» and saves
- THEN subsequent file imports store independent copies of referenced resources

### Requirement: Resource summary in entry parameters

The entry parameters dialog SHALL show the entry's asset mode. In hardlink
mode with `asset_fallback_count > 0` it SHALL additionally report how many
resources were copied because linking failed. Entries without local assets
SHALL show no resource rows.

#### Scenario: Fallback is reported

- GIVEN a hardlink entry where one of three resources was copied after a failed link
- WHEN the user opens its parameters
- THEN the dialog shows hardlink mode and a count/notice for one copied resource
