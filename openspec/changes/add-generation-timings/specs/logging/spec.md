## ADDED Requirements

### Requirement: Generation timings are logged

Every successful synthesis SHALL write one info-level record naming the entry and
the measured cost of the run, in the same three parts the generation snapshot
keeps: `synthesis_ms`, an optional `saving_ms`, and `total_ms`. The record SHALL
be emitted after the recording is published and before the entry's terminal
status is announced, and SHALL carry the entry id so a run can be found in a log
full of other entries' records. A failed or cancelled run SHALL NOT log timings:
there is nothing the listener kept to describe.

The line SHALL use a stable, greppable prefix (`generation timings:`) with
`key=value` tokens, matching the style of the existing `synthesis complete`
record.

#### Scenario: A finished generation logs its costs

- GIVEN an app started with the default log level
- WHEN a synthesis completes successfully
- THEN the log file contains one `generation timings:` record with the entry id
  and `synthesis_ms`, `saving_ms` and `total_ms` values

#### Scenario: A cancelled run logs no timings

- GIVEN an entry whose synthesis is cancelled while it is still running
- WHEN the cancellation completes
- THEN no `generation timings:` record exists for that run
