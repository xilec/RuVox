## ADDED Requirements

### Requirement: Streamed part plan position

The streaming path SHALL expose the position of every emitted `AudioPart` in the
utterance's chunk plan: `chunk_index` — zero-based, `None` for a pause part —
and `chunk_total`, the number of planned chunks with pauses excluded, constant
for every part of one stream. Together they let a consumer derive how many
chunks are done and how many remain without knowing the plan itself.

#### Scenario: Chunk parts report consecutive indexes and one plan size

- GIVEN a text that the chunk budget splits into several chunks
- WHEN it is synthesized through the streaming path
- THEN every chunk part carries a `chunk_index` starting at 0 and increasing by
  one, every part carries the same non-zero `chunk_total`, and pause parts carry
  no `chunk_index`
