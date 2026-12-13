## MODIFIED Requirements

### Requirement: A standalone vulgar fraction is spoken

A vulgar-fraction glyph that does not follow a plain integer SHALL read as a
phrase: `½` «одна вторая», `⅓` «одна третья», `¼` «одна четвёртая», `¾` «три
четвёртых», `⅔` «две третьих», `⅛` «одна восьмая» — every fraction glyph the
Unicode block carries, read through the numeric layer's own words. A fraction
that follows a plain integer SHALL stay for the numeric phase, which reads `3½`
as «три с половиной». A decimal number SHALL NOT take the glyph: the numeric
phase stops after it, so the fraction is read by the compatibility phase instead
of reaching the engine.

#### Scenario: A fraction inside an identifier is spoken

- GIVEN the input "a3½"
- WHEN the pipeline processes it with the reference profile
- THEN the output reads "эй три одна вторая" and contains no U+00BD

#### Scenario: A standalone half becomes words

- GIVEN the input "½ стакана"
- WHEN the pipeline processes it with the reference profile
- THEN the output reads "одна вторая стакана" and contains no U+00BD

#### Scenario: A mixed fraction keeps its numeric reading

- GIVEN the input "3½"
- WHEN the pipeline processes it with the reference profile
- THEN the output reads "три с половиной" (the corpus case, unchanged)

#### Scenario: A fraction after a decimal is spoken

- GIVEN the input "12,5½"
- WHEN the pipeline processes it with the reference profile
- THEN the output reads "двенадцать с половиной одна вторая" and contains no
  U+00BD
