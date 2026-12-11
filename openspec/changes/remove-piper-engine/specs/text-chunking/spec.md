## ADDED Requirements

### Requirement: Chunk limits cover remaining in-process engines
Engine-declared chunk limits SHALL be read from profiles of remaining in-process engines only. The shared splitter SHALL NOT contain a Piper-specific branch.

#### Scenario: remaining engines use their declared limits
- **WHEN** a long text is prepared for Silero Native or TeraTTSv2
- **THEN** the shared splitter uses that engine's declared limit without a Piper code path
