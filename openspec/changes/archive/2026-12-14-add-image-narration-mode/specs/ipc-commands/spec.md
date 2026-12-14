## MODIFIED Requirements

### Requirement: Configuration Commands

The system SHALL provide `get_config()` returning the current `UIConfig`, and
`update_config(patch)` merging a partial `UIConfigPatch` (any subset of the
`UIConfig` fields; omitted fields keep their values) into the current config.
Before persisting, `update_config` SHALL apply the requested TTS engine through
the engine switcher; if the engine cannot be activated (e.g. Silero stack not
spawnable) the command SHALL fail with `config_error` and the previous config
MUST remain on disk.

When the patch changes `code_block_mode`, `english_reading` or `image_mode`,
`update_config` SHALL apply the new text-shaping values to the shared
normalization pipeline immediately after persisting: subsequent synthesis and
preview normalization requests SHALL use the new values without an app
restart. A synthesis already in flight when the settings change MAY finish on
the previous values.

When the patch carries `reading_width` or `reading_scale`, `update_config`
SHALL persist them canonically and `get_config()` SHALL return the persisted
values; the canonicalization rules are defined once in the storage capability
(`Config File Schema`).

#### Scenario: partial patch updates only named fields
- GIVEN a stored config with `theme: "auto"`
- WHEN `update_config` is invoked with `{ theme: "dark" }`
- THEN only `theme` changes, all other fields keep their values, and the config is persisted

#### Scenario: engine switch failure preserves the old config
- GIVEN the Silero engine is unavailable on the system
- WHEN `update_config` is invoked with `{ engine: "silero" }`
- THEN the command fails with `type: "config_error"` and the on-disk config still has the previous engine

#### Scenario: English reading change applies without restart

- GIVEN the pipeline narrates Latin prose
- WHEN `update_config` is invoked with `{ english_reading: "native" }`
- THEN the shared pipeline holds the new preference for the next synthesis,
  and a subsequent `preview_normalize` call resolves Latin prose against it
  without restarting the app

#### Scenario: code block mode change applies without restart
- GIVEN the pipeline is narrating code blocks in brief mode
- WHEN `update_config` is invoked with `{ code_block_mode: "read" }`
- THEN a subsequent `preview_normalize` call reads fenced code blocks in full mode, without restarting the app

#### Scenario: reading typography persists through a patch
- GIVEN a stored config with the default reading typography
- WHEN `update_config` is invoked with `{ reading_width: "wide", reading_scale: 125 }`
- THEN a following `get_config` returns `reading_width: "wide"` and `reading_scale: 125`

#### Scenario: image narration mode change applies without restart

- GIVEN the pipeline is narrating images in `describe` mode
- WHEN `update_config` is invoked with `{ image_mode: "skip" }`
- THEN a subsequent `preview_normalize` call drops image descriptions without restarting the app

### Requirement: Generation Parameters Snapshot (Piper retired)
On every successful synthesis the system SHALL record a `generation` snapshot on the entry describing the parameters that produced the current audio, and SHALL increment the entry's `generation_count` by one. The snapshot SHALL contain:

- the application version at generation time;
- the code block narration mode actually applied to this synthesis (`code_block_mode`: `"brief"` | `"read"`);
- the image narration mode actually applied to this synthesis (`image_mode`: `"skip"` | `"describe"` | `"describe_link"`);
- the sha256 of the normalized text used;
- the stored audio file's codec (from the final file: Ogg Opus, or WAV fallback) and size in bytes;
- the measured cost of the run as `timings: { synthesis_ms, saving_ms, total_ms }`, in whole milliseconds. `synthesis_ms` SHALL cover the engine call, `saving_ms` SHALL be present only when the command performed a separate save pass (a WAV → Opus encode after the engine returned) and SHALL be absent when the engine encoded while it synthesized or no encode ran, and `total_ms` SHALL equal the sum of the two.

Regenerating an entry SHALL overwrite the snapshot and increment `generation_count`. Clearing an entry's audio (audio-only deletion, or load-time validation when the audio file is missing) SHALL clear the snapshot together with the other audio metadata. Entries synthesized by older builds have no snapshot; payloads carry `generation: null` and the commands MUST NOT fail. Snapshots written by earlier builds may carry a `read_operators` field; readers MUST ignore it. Snapshots written before `timings` existed SHALL parse with no `timings` value, the field SHALL be omitted from payloads rather than written as `null`, and a run that produced no measurement SHALL NOT write estimated or zero values.

The snapshot SHALL flow to the frontend as part of entry payloads (`get_entries`, `get_entry`, `entry_updated` events).

#### Scenario: Snapshot recorded on first synthesis
- GIVEN an entry is synthesized successfully on the silero-native engine with speaker `xenia`
- WHEN the synthesis completes
- THEN the entry has `generation_count` equal to 1 and a snapshot with engine `silero_native`, voice `xenia`, a non-null sample rate, the app version, and non-null audio codec and size

#### Scenario: Regeneration refreshes the snapshot
- GIVEN a ready entry with `generation_count` equal to 1 and a snapshot
- WHEN the entry is regenerated successfully with a different voice selected
- THEN the snapshot's voice equals the new voice and `generation_count` equals 2

#### Scenario: Snapshot records the code block mode in effect
- GIVEN the config has `code_block_mode: "brief"` and an entry with a fenced code block is synthesized
- WHEN the synthesis completes
- THEN the snapshot's `code_block_mode` is `"brief"`

#### Scenario: Snapshot records the measured stage costs
- GIVEN an engine that returns a staged WAV for the command to encode
- WHEN the synthesis completes successfully
- THEN the snapshot carries `timings.synthesis_ms`, a non-null `timings.saving_ms`, and `timings.total_ms` equal to their sum

#### Scenario: Engine-side encoding leaves the save measurement absent
- GIVEN the TeraTTS engine, which encodes Opus while it synthesizes
- WHEN the synthesis completes successfully
- THEN the snapshot carries `timings.synthesis_ms` and `timings.total_ms` equal to it, and `saving_ms` is absent

#### Scenario: Snapshot without timings stays readable
- GIVEN a `history.json` whose newest snapshot has no `timings` field
- WHEN the entry is returned to the frontend
- THEN `generation.timings` is absent and the payload is otherwise unchanged

#### Scenario: Snapshot survives while text stays, cleared with audio
- GIVEN a ready entry with a snapshot
- WHEN audio-only deletion runs for the entry
- THEN the entry's `generation` is null while `generation_count` keeps its value

#### Scenario: Legacy entries carry no snapshot
- GIVEN a `history.json` written by a build older than this feature, containing a ready entry with audio
- WHEN the frontend invokes `get_entries`
- THEN the entry is returned with `generation: null` and `generation_count: 0`, and no error is raised

#### Scenario: Legacy snapshot with read_operators parses
- GIVEN a `history.json` whose ready entry carries a snapshot with a `read_operators` field
- WHEN the frontend invokes `get_entries`
- THEN the entry is returned with its snapshot intact minus `read_operators`, and no error is raised

#### Scenario: TeraTTS snapshot records its model identity
- GIVEN an entry synthesized on the TeraTTS engine with `teratts_voice: "ru_m5"`
- WHEN the synthesis completes
- THEN the snapshot has engine `"teratts"`, voice `"ru_m5"`, sample rate `44100`, and a model identity naming the bundle `model_id` and `bundle_version`

#### Scenario: GigaEdge snapshot records its model identity
- GIVEN an entry synthesized on the GigaEdge engine with `gigaedge_voice: "voice_2"`
- WHEN the synthesis completes
- THEN the snapshot has engine `"gigaedge"`, voice `"voice_2"`, sample rate `24000`, and a model identity naming the bundle `model_id` and `bundle_version`

#### Scenario: Snapshot records the image narration mode in effect
- **GIVEN** the config has `image_mode: "describe_link"` and an entry with a Markdown image is synthesized
- **WHEN** the synthesis completes
- **THEN** the snapshot `image_mode` is `"describe_link"`
