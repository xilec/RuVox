## ADDED Requirements

### Requirement: Native routing profiles exclude Piper
The text profile registry SHALL contain no Piper profile. Native code and prose routing SHALL be defined only for profiles of remaining engines.

#### Scenario: no Piper profile is registered
- **WHEN** the application resolves a text profile by engine id
- **THEN** `piper` resolves to no profile and native-routing scenarios cover only remaining engines
