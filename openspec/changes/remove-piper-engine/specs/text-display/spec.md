## ADDED Requirements

### Requirement: Engine-specific labels keep legacy Piper only for old entries
Display helpers SHALL map the legacy `piper` id to its historical label for stored entries, but SHALL NOT list Piper among selectable voices or engines.

#### Scenario: old entry label and current selector
- **GIVEN** an old entry with engine id `piper`
- **WHEN** its parameters are displayed and the engine selector is rendered
- **THEN** the entry shows the legacy Piper label while the selector omits Piper
