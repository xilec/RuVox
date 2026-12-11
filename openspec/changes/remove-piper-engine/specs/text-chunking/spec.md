## REMOVED Requirements

### Requirement: Single splitter for in-process engines
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

## ADDED Requirements

### Requirement: Chunk limits cover remaining in-process engines
Engine-declared chunk limits SHALL be read from profiles of remaining in-process engines only. The shared splitter SHALL NOT contain a Piper-specific branch.

#### Scenario: remaining engines use their declared limits
- **WHEN** a long text is prepared for Silero Native or TeraTTSv2
- **THEN** the shared splitter uses that engine's declared limit without a Piper code path

### Requirement: Single splitter for in-process engines (Piper retired)
In-process engines SHALL share one splitter implementation. The Python sidecar
SHALL keep its own split so that its per-chunk timestamp estimation stays
inside the sidecar, but the limit it applies SHALL arrive from the caller
rather than from a constant declared in the sidecar.

#### Scenario: Sidecar applies the caller's limit

- GIVEN a `synthesize` request that carries a chunk limit of 400 codepoints
- WHEN the sidecar synthesizes a longer text
- THEN no chunk exceeds 400 codepoints
