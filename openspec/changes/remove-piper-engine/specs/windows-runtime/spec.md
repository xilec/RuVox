## ADDED Requirements

### Requirement: Windows runtime without Piper environment
Windows startup SHALL NOT set `PIPER_ESPEAKNG_DATA_DIRECTORY`. The advertised engine set SHALL contain the remaining engines only.

#### Scenario: Windows startup does not configure Piper
- **WHEN** the Windows application starts
- **THEN** no Piper phonemization environment variable is set and no Piper synthesis path is reachable
