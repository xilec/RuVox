## ADDED Requirements

### Requirement: Synthesis Progress Events

While an entry is `processing`, the backend SHALL emit `synthesis_progress`
with payload `{ entry_id, stage, done, total, eta_sec }`. `stage` SHALL be one
of `synthesizing` (the engine is producing audio) or `saving` (the command is
encoding the staged WAV to Opus). `done` and `total` SHALL count the units of
the current stage: synthesized chunks for `synthesizing`, WAV frames for
`saving`. `eta_sec` SHALL be the backend's remaining-time estimate in whole
seconds, or `null` while the stage has no measurement yet. An engine that cannot
report chunk progress SHALL simply not emit a `synthesizing` event; its run then
starts at the `saving` stage.

Events SHALL be throttled to at most about one per second per entry, and the
throttle MUST NOT drop a stage change or the report that completes a stage
(`done == total`). The estimate SHALL be derived from the measured rate over the
recent reports of the stage, not from the whole run, measured from the stage's
first report so engine start-up time is not charged to the first unit, and SHALL
be `0` once the stage completes. No event SHALL be emitted after the entry leaves
`processing` — not even by a blocking encode thread that outlives its aborted
task — and the terminal status still arrives through `entry_updated`.

#### Scenario: Stage change reaches the frontend immediately

- GIVEN an entry whose chunks are still being synthesized
- WHEN the last chunk finishes and the command starts the Opus encode
- THEN a `saving` event is emitted without waiting for the throttle interval,
  with `done: 0` and `total` equal to the WAV header's frame count

#### Scenario: The first report of a stage carries no estimate

- GIVEN a stage that has not completed a single unit
- WHEN its first `synthesis_progress` event is emitted
- THEN `eta_sec` is `null`

#### Scenario: The estimate shrinks as the stage completes

- GIVEN a stage reporting every finished unit at a stable rate
- WHEN `done` grows from one unit to `total`
- THEN each event's `eta_sec` shrinks and the completing report carries `0`

#### Scenario: Reports are throttled to about one per second

- GIVEN a stage that reports more often than once per second
- WHEN several units finish within one second
- THEN at most one event leaves in that second, and the report that completes
  the stage is still emitted
