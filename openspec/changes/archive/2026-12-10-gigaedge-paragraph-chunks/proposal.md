# GigaEdge: paragraph chunks with zero noise

## Why

GigaEdge currently starts the acoustic model once per sentence (180 code points
by default) with the voice's stochastic noise. Experiments on 2026-12-10 showed
that sentence starts give a much less stable rate and F0 than paragraph starts:
on 10 texts / 56 paragraphs the within-text rate CV was 0.058 (median) and F0
CV 0.024, while sentence chunks at 180 characters were 0.432 / 0.150. Carrying
the acoustic state between phrases did not improve rate or F0, so it is not part
of this change.

A paragraph can be longer than the acoustic model's 800-symbol limit. The
engine must cut an over-long paragraph before the limit, at a sentence or word
boundary, instead of failing synthesis.

## What Changes

- GigaEdge prepares one paragraph per acoustic-model start. Blank lines separate
  paragraphs; the 500 ms paragraph pause is inserted between chunks.
- A paragraph longer than 700 code points or 650 marked symbols is cut at a
  sentence boundary, then a word boundary, then at either budget. No chunk
  exceeds 700 code points or 650 marked symbols, leaving room below the
  model's 800 marked symbols and its frame/position guard.
- The VITS noise scales are fixed at 0.0, so the same paragraph produces
  bit-identical audio. A repeated 10-text run confirmed this.
- `format` preserves line breaks for paragraph splitting, collapses a CRLF
  pair into one newline, and still shows the acoustic frontend spaces.
- `gigaedge::profile::CHUNK.limit` follows the 700-code-point chunk budget.
- The GigaEdge engine spec, unit tests, bundle-gated tests and the
  `[Unreleased]` CHANGELOG entry are updated.

## Non-goals

- No acoustic-state transfer, serialization or engine pool; that experiment is
  deferred.
- No parallel synthesis and no shared ORT sessions.
- No changes to normalization, other engines, the UI or the bundle format.
- No listening pass on the 10-text corpus; the decision uses rate/F0 metrics and
  deterministic-audio checks.
