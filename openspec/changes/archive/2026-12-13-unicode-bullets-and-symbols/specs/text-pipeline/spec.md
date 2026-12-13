## ADDED Requirements

### Requirement: Unicode list markers are structure

The structural pass SHALL treat a standard Unicode list-bullet glyph at the start of
a line as structure, the same way it treats `*` and `+`: `•` (U+2022), `‣` (U+2023),
`⁃` (U+2043), `◦` (U+25E6), `▪` (U+25AA) and `▫` (U+25AB), each followed by
whitespace. The marker and its trailing space SHALL be removed, the item text SHALL
stay for the later phases, and the line SHALL NOT begin with a space where the
marker stood. A bullet glyph that is not at the start of a line is not a marker; it
falls to the rule below.

#### Scenario: Unicode bullet marker stripped

- GIVEN the input "• первый пункт\n▪ второй пункт"
- WHEN the pipeline processes it with the reference profile
- THEN the output reads "первый пункт\nвторой пункт" and contains neither glyph

#### Scenario: Inline bullet glyph is a separator

- GIVEN the input "два • три"
- WHEN the pipeline processes it with the reference profile
- THEN the glyph is replaced by a single space and the line reads "два три"

### Requirement: Symbols without a reading become separators

After every narrating phase the leftover-symbol pass SHALL replace with a space
every character outside ASCII that survived all phases, is neither alphanumeric nor
whitespace, is not a combining mark, and has no reading from the symbol tables.
Such a character SHALL NOT reach the engine. A private-use placeholder standing for
a native code block SHALL be kept. A dropped character between two non-space
characters SHALL leave one space; next to whitespace or at a line boundary it SHALL
leave none. ASCII characters SHALL keep their current handling: an ASCII sign is
punctuation every engine frontend reads, and the profile decides whether it is
speech on a native route.

#### Scenario: Pictographs become separators

- GIVEN the input "готово ✔ и провал ✘"
- WHEN the pipeline processes it with the reference profile
- THEN the output contains neither glyph and reads "готово и провал"

#### Scenario: An unknown relational glyph does not glue its neighbours

- GIVEN the input "множество ∖ пустое"
- WHEN the pipeline processes it with the reference profile
- THEN the glyph is gone and the two words stay separate

#### Scenario: ASCII signs keep the profile's handling

- GIVEN the input "12.5%" and a profile that keeps digits and units native
- WHEN the pipeline processes it
- THEN the percent sign stays and the fragment is untouched

#### Scenario: A native code block survives the pass

- GIVEN a profile that routes code blocks `Native` and a fenced block behind its
  private-use placeholder
- WHEN the pipeline runs the leftover-symbol pass
- THEN the placeholder is kept and the block text is restored unchanged
