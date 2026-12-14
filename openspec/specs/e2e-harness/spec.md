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

### Requirement: Bundle download event replay

The test-only bridge SHALL record backend `bundle_download_started`, `bundle_download_progress` and `bundle_download_finished` events with monotonically increasing sequence numbers and SHALL expose them through `POST /events` on the same loopback listener and under the same gates as `/invoke`. The poll body SHALL accept an optional `cursor` (default `0`); the JSON response SHALL contain `events` — each with `seq`, `name` and the unchanged event `payload`, in emission order — and `next_cursor`, the sequence number of the last returned event. The endpoint SHALL return only events whose `seq` is greater than the cursor, SHALL cap a response at 256 events without skipping the remainder, and SHALL retain at most 4096 events, dropping the oldest first. `OPTIONS /events` SHALL receive the same CORS preflight as `/invoke`, and a non-loopback web origin SHALL be rejected.

#### Scenario: Real bundle events are recorded in order

- **GIVEN** a build with `e2e-bridge` and the emitter tap active
- **WHEN** the backend emits `bundle_download_started`, `bundle_download_progress` and `bundle_download_finished` for one engine
- **THEN** the queue holds those three events in that order, with unchanged payloads and increasing `seq` values

#### Scenario: Poll returns only events after the cursor

- **GIVEN** three events with `seq` 1, 2 and 3 are queued
- **WHEN** the runner POSTs `{ "cursor": 1 }` to `/events`
- **THEN** the response contains only `seq` 2 and 3 and `next_cursor` is 3

#### Scenario: Idle poll keeps the cursor

- **GIVEN** the queue is empty or fully consumed
- **WHEN** the runner POSTs `{ "cursor": 3 }` to `/events`
- **THEN** the response contains an empty `events` array and `next_cursor` is 3

#### Scenario: Large replay is paged

- **GIVEN** 260 events are queued
- **WHEN** the runner POSTs `{ "cursor": 0 }`, then polls again with the returned `next_cursor`
- **THEN** the first response holds 256 events with `next_cursor` 256 and the second holds the remaining four

#### Scenario: Queue overflow drops the oldest events

- **GIVEN** more than 4096 events were emitted
- **WHEN** the runner polls from cursor 0
- **THEN** at most 4096 most recent events are returned and their `seq` values keep increasing

#### Scenario: Unrelated backend events are not forwarded

- **GIVEN** the emitter fires `model_loading` and `entry_updated`
- **WHEN** the runner polls `/events`
- **THEN** neither name appears in the response

#### Scenario: Preflight and origin policy cover the new path

- **GIVEN** the bridge is enabled
- **WHEN** the runner sends `OPTIONS /events` with a loopback `Origin`, then a `POST /events` with a foreign `Origin`
- **THEN** the preflight returns 204 with the bridge's CORS headers and the foreign-origin POST returns 403

#### Scenario: Event replay is absent without the feature

- **GIVEN** a build compiled without `e2e-bridge`
- **WHEN** the application starts with `RUVOX_E2E_BRIDGE_PORT` set
- **THEN** no event queue or `/events` endpoint exists in the binary and `e2e_bridge_compiled()` is false

