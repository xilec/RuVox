# Align engine chunk specs with the ownership move

## Why

`move-engine-text-profiles` moved `chunk` and `markup` out of
`tts-contract::TextProfile` and made every engine declare its chunk bound and
pauses next to its text code. The sync updated `text-pipeline`,
`text-chunking`, `multi-language-synthesis` and `tts-engine`, but three
requirements that describe the same planning data stayed behind:
`piper-engine` ("Bounded chunking before synthesis", "Paragraph pauses"),
`teratts-engine` ("Chunking under the seconds limit") and one
`text-chunking` scenario still say the limit and pauses come from "the text
profile", and `piper-engine` even forbids the engine from declaring a limit of
its own. `text-pipeline` also names only the `ttsd` sidecar as the
application-adapter case, while the Piper adapter follows the same rule.

Specs are the source of truth; leaving the contradiction would tell the next
engine author to put the bound back into the profile.

## What Changes

- `piper-engine`: the bound and the paragraph pause come from the engine's
  declared planning data (`src-tauri/src/tts/piper/profile.rs`), not from the
  profile; drop the "SHALL NOT declare a chunk limit of its own" sentence.
- `teratts-engine`: the seconds limit and the pauses come from
  `teratts::profile::CHUNK`.
- `text-chunking`: the shared splitter is parameterized by the engine's
  declared chunk bound.
- `text-pipeline`: the application-adapter exception names the Piper adapter
  as well as the `ttsd` sidecar.

No behavior or code changes: the requirements are reworded to match the
implementation that `move-engine-text-profiles` already shipped.
