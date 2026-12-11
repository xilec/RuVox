## REMOVED Requirements

### Requirement: Synthesis output contract and model identity
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

## ADDED Requirements

### Requirement: Model rate is authoritative without Piper comparison
The TeraTTSv2 adapter SHALL take its sample rate from the bundle manifest. Its requirements SHALL NOT refer to Piper as a comparison engine.

#### Scenario: manifest rate is used
- **WHEN** TeraTTSv2 loads a bundle with a declared sample rate
- **THEN** that rate is used without consulting a Piper profile or configuration field

### Requirement: Synthesis output contract and model identity (Piper retired)
`TtsEngine::synthesize` SHALL write a mono 44 100 Hz PCM16 WAV to `out_wav`
and return `duration_sec` equal to the actual audio duration. The shared
ignores it; the Opus encoder resamples 44.1 → 48 kHz on its existing off-list
path. `model_info` SHALL return the manifest `model_id` with the
`bundle_version` and the sha256 of `manifest.json` (a small file, safe to hash
at load time).

#### Scenario: WAV properties match the model

- GIVEN a successful synthesis
- WHEN the output file is inspected
- THEN it is mono, PCM16, 44 100 Hz, and its duration equals the returned
  `duration_sec` within one sample

#### Scenario: The configured sample rate does not change the file

- GIVEN `sample_rate: 24000` in the config
- WHEN TeraTTS synthesizes
- THEN the WAV is still 44 100 Hz

#### Scenario: Model identity is reported

- GIVEN a loaded bundle with `model_id: "terattsv2-distilled"` and
  `bundle_version: 1`
- WHEN `model_info` is queried
- THEN the name contains both values and the sha256 is the manifest's
