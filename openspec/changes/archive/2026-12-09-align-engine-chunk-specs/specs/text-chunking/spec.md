# Delta: text-chunking

## MODIFIED Requirements

### Requirement: Single splitter for in-process engines

In-process engines SHALL share one splitter implementation. The Python sidecar
SHALL keep its own split so that its per-chunk timestamp estimation stays
inside the sidecar, but the limit it applies SHALL arrive from the caller
rather than from a constant declared in the sidecar.

#### Scenario: Both in-process engines call the same splitter

- GIVEN the Piper and Silero-native engines
- WHEN either synthesizes a long text
- THEN the split comes from the shared implementation parameterized by that
  engine's declared chunk bound

#### Scenario: Sidecar applies the caller's limit

- GIVEN a `synthesize` request that carries a chunk limit of 400 codepoints
- WHEN the sidecar synthesizes a longer text
- THEN no chunk exceeds 400 codepoints
