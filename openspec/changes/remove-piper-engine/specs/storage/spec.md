## ADDED Requirements

### Requirement: Legacy Piper values remain readable
The config and history schemas SHALL keep accepting `piper` as a legacy engine id for stored entries and their audio references. New synthesis SHALL NOT select Piper, and `piper_voice` SHALL be ignored on load. No user data file SHALL be rewritten by this change.

#### Scenario: old entry stays playable
- **GIVEN** a history entry whose engine id is `piper` and whose audio file exists
- **WHEN** the application loads history and plays the entry
- **THEN** the entry is displayed and its audio plays, while new synthesis uses a remaining engine
