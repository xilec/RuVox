## ADDED Requirements

### Requirement: Compatibility forms are read through their base character

Before the numeric and Latin phases the pipeline SHALL spell the reading of
every letterlike letter and every super/subscript character: `ℂ ℍ ℕ ℙ ℚ ℝ ℤ`
read «цэ аш эн пэ ку эр зэ», `⁰¹²³⁴⁵⁶⁷⁸⁹` read «ноль … девять», `ⁿ ⁱ` read
«эн и», and `⁺⁻⁼` / `₊₋₌` read «плюс минус равно». The words are spelled before
the later phases, so no compatibility form reaches the engine.

#### Scenario: A letterlike letter reads as its letter

- GIVEN the input "гомеоморфно подмножеству ℝⁿ"
- WHEN the pipeline processes it with the reference profile
- THEN the output reads "гомеоморфно подмножеству эр эн" and contains no U+211D

#### Scenario: A subscript digit reads as a digit

- GIVEN the input "φ₁ и φ⁻¹"
- WHEN the pipeline processes it with the reference profile
- THEN the output reads "фи один и фи минус один" and contains no U+2081

#### Scenario: A superscript reads after its base

- GIVEN the input "ℝ²"
- WHEN the pipeline processes it with the reference profile
- THEN the output reads "эр два" and contains no U+00B2

### Requirement: A standalone vulgar fraction is spoken

A vulgar-fraction glyph that does not follow a standalone number SHALL read as
a phrase: `½` «одна вторая», `⅓` «одна третья», `¼` «одна четвёртая», `¾` «три
четвёртых», `⅔` «две третьих», `⅛` «одна восьмая» — every fraction glyph the
Unicode block carries, read through the numeric layer's own words. A fraction
that follows a standalone number SHALL stay for the numeric phase, which reads
`3½` as «три с половиной».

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

### Requirement: Set and relation glyphs are named

The math symbol table SHALL carry a reading for `−` (U+2212), `∖`, `∘`, `≅` and
`↑` — «минус», «минус», «кружок», «приблизительно равно», «стрелка вверх» — so
the special-symbols phase speaks them instead of the separator rule dropping
them.

#### Scenario: A set difference is spoken

- GIVEN the input "A ∖ B"
- WHEN the pipeline processes it with the reference profile
- THEN the output reads "а минус бэ" and contains no U+2216
