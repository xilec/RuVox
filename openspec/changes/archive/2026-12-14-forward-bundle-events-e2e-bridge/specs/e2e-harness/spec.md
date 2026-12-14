## ADDED Requirements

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
