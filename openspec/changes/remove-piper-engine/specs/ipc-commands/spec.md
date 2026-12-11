## REMOVED Requirements

### Requirement: Piper Voice Download Command
**Reason**: Piper is no longer a selectable engine; its voice files still required a download and its signal score was the worst of all engines.
**Migration**: Existing entries keep their audio and legacy engine id; users choose a remaining engine for new synthesis.

### Requirement: Piper voice auto-download on synthesis
**Reason**: Piper is no longer a selectable engine; its voice files still required a download and its signal score was the worst of all engines.
**Migration**: Existing entries keep their audio and legacy engine id; users choose a remaining engine for new synthesis.

## ADDED Requirements

### Requirement: Available engines exclude Piper
The availability response SHALL NOT expose a `piper` entry, and the config response SHALL NOT carry `piper_voice` as a selectable field. Legacy `piper` values in stored data SHALL remain deserializable.

#### Scenario: availability probe omits Piper
- **WHEN** the application probes available engines
- **THEN** the response contains only Silero, Silero Native, TeraTTSv2 and GigaEdge entries
