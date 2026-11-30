# Delta: teratts-engine

## MODIFIED Requirements

### Requirement: Russian accentuation through RUAccent dictionary mode

The adapter SHALL accentuate Russian segments with the bundled RUAccent
dictionary mode: load the four gzip dictionaries, apply `yo_words` and `accents`
word-by-word to `<ru>` spans, preserve the source casing, and leave a word
unchanged when no entry exists. It SHALL NOT load or call the RUAccent neural
models. A word that already carries an explicit `+` SHALL be left untouched —
the mark is authoritative and MUST NOT be duplicated. Homographs that only the
full neural mode resolves (`замок`) SHALL remain unresolved; this limitation
SHALL be documented. English segments SHALL bypass accentuation entirely: the
English frontend SHALL NOT add or remove stress marks.

Because RUAccent stores one accent per word form, the dictionary cannot
distinguish the genitive of a year («го́да», «1914 года», «с прошлого года»)
from the colloquial plural («года́»). The adapter SHALL correct this one form
after the dictionary step: the word «года» SHALL be accentuated as «г+ода»,
preserving the source casing, regardless of the dictionary entry.

#### Scenario: A dictionary word receives stress

- GIVEN the word "молоко" present in `accents.json.gz`
- WHEN the adapter accentuates it
- THEN the output carries the dictionary's `+` position

#### Scenario: Explicit stress wins

- GIVEN the word "молок+о" with an explicit mark
- WHEN the adapter accentuates the span
- THEN the word is unchanged and carries exactly one `+`

#### Scenario: Unknown word stays untouched

- GIVEN a word absent from every dictionary
- WHEN the adapter accentuates the span
- THEN the word is returned unchanged

#### Scenario: `ё` words are applied

- GIVEN a word present in `yo_words.json.gz`
- WHEN the adapter accentuates the span
- THEN the word is returned in its `ё` spelling with the dictionary stress

#### Scenario: English segment is not accentuated

- GIVEN an English segment "Kubernetes cluster"
- WHEN the adapter prepares it
- THEN the text is unchanged and contains no `+` marks

#### Scenario: The year genitive «года» is stressed on the o

- GIVEN `accents.json.gz` carries «года» → «год+а» (the colloquial plural)
- WHEN the adapter accentuates the word "года"
- THEN the output is «г+ода», not the dictionary's «год+а»
