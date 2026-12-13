## ADDED Requirements

### Requirement: A bar in prose is a word boundary

A `|` that survived the table, code and symbol phases SHALL become a word
boundary: no character in its place, and a space only where it stood between two
words. The inline-code reading of a bar SHALL stay unchanged.

#### Scenario: An absolute-value bar in a formula

- GIVEN the input `график |х|`
- WHEN the pipeline processes it with the reference profile
- THEN the output reads «график х» and contains no `|`

### Requirement: A number before a Greek letter is read

A digit run directly followed by a Greek letter SHALL be read as a number. A
digit run directly followed by a Latin letter SHALL still be declined as an
alphanumeric identifier.

#### Scenario: A formula with a coefficient

- GIVEN the input `[0, 2π)`
- WHEN the pipeline processes it with the reference profile
- THEN the output reads «ноль, два пи» and contains no digit

#### Scenario: A Latin identifier stays with the identifier phase

- GIVEN the input `3d`
- WHEN the pipeline processes it with the reference profile
- THEN the numeric layer does not claim it
