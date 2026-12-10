# Design

## One declared value, shorter

`Pauses::segment_ms` is documented as the silence at a language-segment
boundary, and the engine also uses it for the forced chunk join inside a
segment. Both are the same kind of join: the text continues, only the model
call changed. 40 ms is long enough to mark the switch (about two decoder
frames) and short enough to keep a phrase such as "скажи hello world и
продолжи" connected.

The paragraph pause stays 250 ms. It is a different break: the source had a
blank line, and the listener expects a longer beat.

## Rejected alternatives

- **Keep 200 ms in the profile and pass 40 ms only from the contract.** The
  sidecar would sound different from the desktop app, and the value would have
  two homes for no reason.
- **Zero milliseconds.** A hard splice at a language switch can clip the
  decoder's tail and remove the only audible cue that the voice changed.
- **Add `span_ms` to `Pauses`.** A new shared field for one engine value means
  touching every profile and both hosts; the declared segment pause already
  names this boundary.
- **Detect a paragraph break at the span boundary and use 250 ms there.** The
  plan does not carry that information across segments today, and the user
  asked for the shorter gap, not for a smarter one. Left as a non-goal.
