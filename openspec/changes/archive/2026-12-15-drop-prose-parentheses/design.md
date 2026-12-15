## Context

The pipeline assumes in `read_leftover_symbols` that ASCII
punctuation is handled by every engine frontend: `is_unread_symbol` excludes
ASCII, so a surviving `(` or `)` is handed to the model. Silero's frontend
filters against an alphabet that has no parentheses, so its readability probe
reports `(` and the preview blocks synthesis. TeraTTS's indexer and GigaEdge's
voice alphabet both contain `(` and `)`, so removing parentheses for every
profile would change those engines for a Silero-only defect.

## Decisions
D1. Declare the policy in `TextProfile` as `parentheses: Parentheses`, with
`Keep` and `Drop`. The field sits next to `single_quote`, the existing
precedent for one piece of punctuation whose handling belongs to the engine's
text stage. Silero sidecar and native profiles set `Drop`; TeraTTS, GigaEdge
and the test-only native profile set `Keep`.

Rejected: dropping parentheses unconditionally in the pipeline. That would
alter TeraTTS and GigaEdge normalized text even though their alphabets carry
parentheses, and it would also strip legitimate English parentheses from the
`Any`-charset native profile.

Rejected: handling parentheses only in the Silero adapter. Both Silero readers
would need the same conversion, and the readability probe would either keep
blocking the preview or have to hide a character the frontend really filters.

D2. Drop, do not narrate. Parentheses carry no word content, and the product
documentation already shows the canonical example without them:
`getUserData()` → «гет юзер дата». Reading them aloud as «открывающая скобка»
in prose would be noisy; code narration keeps that explicit reading because it
is necessary for code. Dropping uses the same boundary rule already used for
other structural symbols: insert one space when the dropped glyph sits between
two non-whitespace characters, and collapse the duplicate when the next
character is already whitespace.

D3. Read the field once at the start of `process_for_engine`, like
`mark_stress`, so an engine switch cannot inherit the previous profile's
decision. `TTSPipeline::new` defaults to keeping parentheses until a profile is
provided.

D4. The reference profile stays the strict Silero contract and sets `Drop`;
the existing drift guard between the sidecar profile and the reference profile
continues to pass. TeraTTS's `english_narrated` fixture keeps its parentheses,
proving the policy is profile-driven.

## Risks / Trade-offs

- [Position mapping] Dropping two characters changes normalized length and
  offsets for texts containing prose parentheses. The Silero golden fixtures and
  their char maps are regenerated and reviewed; the mapping still maps each
  surviving character to its source range.
- [Parentheses inside code-like spans] Inline code, code blocks, URLs and
  numeric spans consume parentheses before the leftover phase, so their existing
  readings are unchanged. A parenthesis inside an identifier-like prose token
  that survives to the leftover phase is dropped as a boundary, which matches
  the documented parenthesis-free normalization.
- [A user expecting punctuation to be spoken] The model's alphabet cannot read
  parentheses; keeping them either blocks the preview or is dropped silently by
  the engine. Removing them in the pipeline makes the preview and the model
  input agree.
