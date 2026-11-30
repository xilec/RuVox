## Why

TeraTTSv2's text frontend accentuates Russian with the bundled RUAccent
dictionary, which keeps a single accent per word form. Its entry for «года» is
the colloquial plural («года́»), so every genitive year phrase — «1914 года»,
«с прошлого года» — is read with the stress on «а». In prose that form is
almost always the genitive of a year, where the stress belongs on «о»
(«го́да»); a native listener hears «года́» as a mispronunciation.

## What Changes

- `teratts-engine` "Russian accentuation through RUAccent dictionary mode": the
  adapter corrects this one word form after the dictionary step — «года»
  becomes «г+ода» (casing preserved), while explicit `+` marks and every other
  dictionary entry keep their current behavior.
- `teratts/src/text.rs`: a documented special case in the word filter plus a
  unit test over a dictionary fixture that carries the RUAccent entry
  («года» → «год+а»).

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `teratts-engine`: the dictionary-mode requirement gains the «года»
  correction and its scenario.

## Impact

- Affected specs: `teratts-engine`.
- Affected code: `teratts/src/text.rs` (word filter), one unit test.
- User-visible: TeraTTSv2 reads the year genitive «года» with the stress on
  «о». The colloquial plural «года́» (rare; the standard plural is «го́ды»)
  is read the same way.

## Non-goals

- Installing a stress model or switching to the RUAccent neural mode.
- Changing the other «год» forms: «году» keeps the dictionary accent (correct
  for the dative «к го́ду»); the locative «в году́» still needs context the
  dictionary cannot supply.
- Patching the RUAccent bundle: it is downloaded per version and its accent
  map is shared by both engines.
