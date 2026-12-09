## Context

The epic (#415) has five stages; stage 1 built the streaming contract
(`tts-engine`) and moved `Span` into `tts-contract`. This is stage 2: give each
engine its text profile and take engine planning data out of the shared
profile, so stages 3–4 can implement `StreamingEngine` without importing
anything from `tts-normalize`.

## Decisions

### `TextProfile` keeps only what the pipeline must know

The profile answers one question: which fragments must the pipeline rewrite and
how. Chunk boundaries, pauses and markup answer a different question: how does
the engine render the text it receives. Keeping both in one struct made the
pipeline crate the owner of model limits and made every host import numbers it
never uses. `TextProfile` therefore keeps `languages`,
`reads_latin_natively`, `route`, `digits`, `units`, `stress` and `charset`; the
planning types stay in `tts-contract` as data any engine can declare.

### Planning data lives next to the engine's text code

| Engine | Profile | Planning data | Why here |
|---|---|---|---|
| TeraTTS | `teratts::profile::PROFILE` | `CHUNK` | engine crate owns segments, tags and the decoder limit |
| GigaEdge | `gigaedge::profile::PROFILE` | `CHUNK` | crate owns sentence splitting and pauses |
| Silero Native | `silero_native::profile::PROFILE` | `CHUNK` | crate owns its chunking constant |
| Piper | `src-tauri::tts::piper::profile::PROFILE` | `CHUNK` | the adapter drives `piper-rs` chunking; no engine crate |
| Silero (ttsd) | `src-tauri::tts::silero::profile::PROFILE` | `CHUNK` | the engine is a Python subprocess and has no crate |

The application registry re-exports these declarations rather than duplicating
them, and `profile_for` stays total over `EngineKind::ALL`.

### `tts-normalize` keeps one reference profile

`process_with_char_mapping` and `builtin_contains` are compatibility entry
points that must work without an engine in hand; their contract is the strict
Silero one the golden corpus was recorded under. It is declared once as
`REFERENCE_PROFILE` and documented as a compatibility reference, not an engine
profile. The `ttsd` profile states the same contract independently (its engine
implements it), and a unit test in the app module keeps the two equal.

### The pause policy moves to the engine contract as one method

G3 used to read `text_profile().chunk.pauses.paragraph_ms`. After the move the
profile no longer carries it, and leaving the rule reading nothing would drop a
real guarantee. `StreamingEngine::paragraph_pause()` makes the engine declare
the silence it inserts after a paragraph break; the rule checks that the
declared silence really appears as zero samples. `Duration::ZERO` preserves the
current "the engine narrates the break instead" case (Silero family, ttsd), so
G3 skips exactly as it skips a zero pause today.

### Test fixtures, not test dependencies

`tts-normalize`'s pipeline tests need many profiles but must not depend on the
engine crates (that would pull ONNX Runtime into a text-only crate). They keep
test-local fixtures under `src/pipeline/tests/profiles.rs`; the corpus harness
mirrors the Silero Native contract. The app's `NATIVE_EN_PROFILE` stays the
only profile no engine ships, used by the golden harness and the dictionary
tests, and a registry test keeps it unreachable from `profile_for`.

## Risks

- A profile could drift between the engine declaration and the app registry.
  Mitigated by re-exporting the declarations instead of copying them, and by
  keeping the existing drift tests (Silero pair, chunk bounds).
- The `ttsd` sidecar and the pipeline reference could diverge. Mitigated by the
  equality test in `src-tauri/src/tts/silero/profile.rs`.
- G3 could become vacuous if an engine declares a zero pause insincerely. This
  is inherent to a declaration-based check; the stub engine in the harness now
  declares 50 ms and fails the rule, proving the rule still bites.
