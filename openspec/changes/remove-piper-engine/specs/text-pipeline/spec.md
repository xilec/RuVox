## ADDED Requirements

### Requirement: Pipeline profiles exclude Piper
The normalizer's profile registry SHALL NOT expose a Piper profile. Oversized-input scenarios that previously described Piper's bounded chunks SHALL instead describe the remaining in-process engines.

#### Scenario: oversized input uses a remaining engine
- **GIVEN** an input over 100000 characters and an active remaining engine
- **WHEN** the text is ingested
- **THEN** normalization proceeds under that engine's profile with no Piper-specific branch
