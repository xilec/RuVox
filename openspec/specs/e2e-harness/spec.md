# e2e-harness Specification

## Purpose

Test-only infrastructure that lets browser E2E tests exercise the real RuVox command handlers with isolated data and model fixtures.

## Requirements


### Requirement: Test-only IPC bridge

The application SHALL provide a localhost HTTP bridge that forwards named Tauri commands and typed arguments to the same handlers used by the production `invoke_handler`. The bridge SHALL be compiled only with the `e2e-bridge` Cargo feature and SHALL listen only when `RUVOX_E2E_BRIDGE_PORT` is set. Without either condition, the application MUST NOT expose the endpoint.

#### Scenario: Bridge disabled by default

- **GIVEN** a build without the `e2e-bridge` feature
- **WHEN** the application starts with or without `RUVOX_E2E_BRIDGE_PORT`
- **THEN** no bridge listener exists and no bridge code is present in the binary

#### Scenario: Real command through the bridge

- **GIVEN** a build with `e2e-bridge` and `RUVOX_E2E_BRIDGE_PORT` set to a loopback port
- **WHEN** the runner POSTs `{ "cmd": "get_config", "args": {} }` to `/invoke`
- **THEN** the endpoint returns the same `UIConfig` the production `get_config` command returns

#### Scenario: Unknown command is typed

- **GIVEN** the bridge is enabled
- **WHEN** the runner POSTs an unknown command name
- **THEN** the response is a typed `CommandError` JSON, not a panic or an empty body

### Requirement: Isolated E2E data root

The system SHALL resolve the application data root from `RUVOX_DATA_DIR` when the variable is set, using it for configuration, history, bundles, logs and preview files. When the variable is unset, resolution SHALL follow the existing platform behavior.

#### Scenario: Override keeps two runs apart

- **GIVEN** two processes with different `RUVOX_DATA_DIR` values
- **WHEN** both write a config and download a bundle
- **THEN** neither run observes the other's config or bundle files

#### Scenario: Default unchanged

- **GIVEN** `RUVOX_DATA_DIR` is unset
- **WHEN** the application resolves its data root
- **THEN** the platform-specific default path is used

### Requirement: E2E artifacts

The E2E runner SHALL capture a screenshot for each scenario step and write a `manifest.json` containing the commit, timestamp, browser, viewport, step results and screenshot hashes. Screenshots SHALL be diagnostic artifacts for human review; the runner MUST NOT gate a scenario on pixel equality.

#### Scenario: Step artifacts are complete

- **GIVEN** a scenario with three steps
- **WHEN** the scenario finishes
- **THEN** `manifest.json` lists all three steps and each referenced PNG exists with a matching hash
