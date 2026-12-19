## ADDED Requirements

### Requirement: Media keys configuration command

`update_config(patch)` SHALL accept `media_keys_enabled: Option<bool>`. A patch
carrying that field SHALL persist it and SHALL start or stop the system media
player registration so the change takes effect without restarting the
application. A patch without the field SHALL leave the current registration
state untouched.

#### Scenario: Disable media keys at runtime

- GIVEN the media player is registered and `media_keys_enabled` is true
- WHEN `update_config({ media_keys_enabled: false })` succeeds
- THEN the stored config has `media_keys_enabled: false`
- AND the D-Bus name or SMTC session is released

#### Scenario: Enable media keys after a failed startup

- GIVEN registration failed at startup and no media player is registered
- WHEN `update_config({ media_keys_enabled: true })` succeeds
- THEN registration is attempted again

#### Scenario: Unrelated patch keeps the current registration

- GIVEN `media_keys_enabled` is false and no media player is registered
- WHEN `update_config({ theme: "dark" })` succeeds
- THEN registration is not started
