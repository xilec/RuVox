## ADDED Requirements

### Requirement: Neural accentuation through the optional RUAccent component

The TeraTTS text frontend SHALL accentuate Russian text with the neural RUAccent
pipeline when the optional `ruaccent-nn` component is installed. The pipeline
SHALL run on the normalized text before chunking, in sentence windows of at most
512 subword tokens, so context-dependent homographs are resolved from the
surrounding sentence. It SHALL mark stress with the `+` notation the engine
already consumes.

The pipeline SHALL consist of the stress-usage classifier, the ё-homograph
resolver, the omograph resolver and the character-level accent model, with the
Hugging Face tokenizers that ship next to them.

Explicit `+` marks from the text or the user dictionary SHALL remain
authoritative and SHALL NOT be re-accented.

If the component is missing or fails to load, the frontend SHALL fall back to the
dictionary mode and log a warning; a missing or broken accent component SHALL NOT
fail synthesis.

#### Scenario: Context-dependent year forms

- GIVEN the `ruaccent-nn` component is installed
- WHEN «В 1914 году город был столицей» and «До 1914 года это был посёлок» are
  synthesized
- THEN «году» carries the locative stress («год+у») instead of the dictionary's
  dative «г+оду»
- AND «года» carries the genitive stress («г+ода») instead of the dictionary's
  «год+а»

#### Scenario: Homographs resolved from context

- GIVEN the neural pipeline is active
- WHEN «На двери висит замок» and «Старый замок стоял на горе» are synthesized
- THEN the first «замок» is stressed «зам+ок» and the second «з+амок»

#### Scenario: Function words stay unmarked

- GIVEN the neural pipeline is active
- WHEN a sentence starts with a preposition or a particle
- THEN the function word carries no `+` mark, unlike the dictionary mode

#### Scenario: Fallback without the component

- GIVEN the component is not installed
- WHEN a text is synthesized
- THEN the dictionary mode accents the text as before
- AND synthesis succeeds

#### Scenario: Broken component falls back

- GIVEN the component directory exists but a model file is corrupt
- WHEN synthesis starts
- THEN the engine logs a warning, uses the dictionary mode and completes
  synthesis
