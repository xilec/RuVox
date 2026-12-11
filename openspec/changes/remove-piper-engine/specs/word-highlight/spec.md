## ADDED Requirements

### Requirement: Timestamp producers exclude Piper
Word timestamps SHALL be produced by the remaining engine adapters. Legacy Piper timestamp files SHALL still load for old entries.

#### Scenario: legacy timestamps still load
- **GIVEN** an old entry with a timestamp file produced by Piper
- **WHEN** the viewer loads timestamps
- **THEN** word highlighting works from that file, and no new synthesis writes Piper timestamps
