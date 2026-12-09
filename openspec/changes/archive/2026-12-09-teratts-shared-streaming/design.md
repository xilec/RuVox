# Design

## One planning home

`teratts::plan` owns the decision the adapter used to own. The functions were
moved verbatim (same span walk, same prefix trim, same merge rule), so the
application's audio, timestamps and char mapping do not move. The adapter now
imports them; the shared contract uses the same functions, so a host and the
engine cannot disagree about a segment boundary.

The module is public (`teratts::plan`) because the application adapter still
consumes it directly until the `TimedEngine` migration; it is not a second
semantic layer, just the single implementation.

## Cancellation bridge

The inherent streaming API takes an `AtomicBool`, the shared contract takes a
`CancelToken`. The contract implementation keeps an `AtomicBool` that starts at
`cancel.is_cancelled()` (so a token cancelled before the call stops the engine
in `plan_chunks`, before any audio) and polls the token on both sides of every
sink call: a host that cancels from inside the sink stops the plan before the
next part, and the closure sets the flag so the engine's own between-chunk
checks agree. After a cancel the sink sees no further call; the engine returns
`Cancelled`, the contract maps it to the shared variant, and the instance stays
usable.

## Contract accessors

The bundle voices and the 44.1 kHz rate are read once at load and stored next
to the bundle, so `voices()` and `sample_rate()` cannot fail after a successful
load. `paragraph_pause()` reports `CHUNK.pauses.paragraph_ms` (250 ms), which is
the silence the chunker inserts after a paragraph break; the same `CHUNK` value
feeds the policy and the segment pause, so a change moves the audio and the
declaration together. `load` calls the plain default-lane constructor; the
thread-counted constructors remain inherent APIs for tools and parity tests.

## Validation and text

Voice first, then text: an unknown id returns `VoiceUnknown` with the bundle
ids, then empty, whitespace-only or wordless text returns `InvalidText`; both
happen before the plan runs, so nothing reaches the sink. Spans are clamped to
the text and walked linearly; kinds other than a language annotation keep the
Russian segment, matching the adapter.

## Why no changelog entry

The application still calls the inherent buffered/streaming APIs; the contract
is an engine capability until the host migration in stage 5. Nothing the user
sees changes in this PR.
