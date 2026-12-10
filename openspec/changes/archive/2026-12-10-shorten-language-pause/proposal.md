# Shorten the TeraTTSv2 language-segment pause

## Why

The engine inserts 200 ms at every language-segment boundary. In mixed
Russian/English prose that gap lands mid-sentence and reads as a sentence break,
so the narrator sounds choppy around every English term. The paragraph pause
(250 ms) already carries real paragraph breaks; the segment pause only needs to
keep the language switch audible without splitting the phrase.

## What Changes

- `teratts::profile::CHUNK.pauses.segment_ms` moves from 200 to 40 ms, so the
  contract path, the app adapters and the chunk joins all use the shorter
  pause.
- The paragraph pause stays 250 ms, and the declared
  `StreamingEngine::paragraph_pause()` value does not change.
- The `teratts-engine` spec scenario and the profile unit test pin the new
  value; `CHANGELOG.md` gets a one-line user-visible note.

## Non-goals

- No change to the paragraph pause, the chunk limit, the text pipeline or the
  GigaEdge/Silero/Piper profiles.
- No per-boundary policy that distinguishes a paragraph break from a language
  switch; the segment pause stays one value.
