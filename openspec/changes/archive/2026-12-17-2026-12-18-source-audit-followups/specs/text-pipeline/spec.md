## ADDED Requirements

### Requirement: Latin prose words with diacritics

The pipeline SHALL treat a run of Unicode Latin letters, including accented
letters and attached combining marks, as one English prose word.

When the active profile routes Latin prose `Narrate`, the pipeline SHALL fold
Latin diacritics, attached combining marks and common Latin ligatures to their
ASCII base letters before English lookup and transliteration, and SHALL NOT
leave ASCII Latin letters in the narrated output. Non-Latin characters and their
marks SHALL remain untouched.

When the active profile routes Latin prose `Native`, the word SHALL survive with
its original spelling and SHALL be annotated as a prose-Latin span.

#### Scenario: A French name with an accent is narrated

- GIVEN the input `Société des tramways algériens` and the GigaEdge profile
- WHEN the pipeline processes it
- THEN the output is `сосит дес трамвэйс алджеринс` and contains no Latin letter

#### Scenario: A Portuguese name with a cedilla is narrated

- GIVEN the input `Lourenço Marques` and the GigaEdge profile
- WHEN the pipeline processes it
- THEN the output is `лауренко марквес` and contains no Latin letter

#### Scenario: Native route keeps the original spelling

- GIVEN the input `Société` and a profile that routes Latin prose `Native`
- WHEN the pipeline processes it
- THEN the text is unchanged and the word has a prose-Latin span

#### Scenario: A decomposed accent cluster is narrated

- GIVEN a decomposed `Société` (`Socie` + U+0301 + `te` + U+0301) and the
  GigaEdge profile
- WHEN the pipeline processes it
- THEN the output is `сосит` and contains no Latin letter or combining mark

#### Scenario: A dotted capital I word is narrated

- GIVEN the input `İstanbul` and the GigaEdge profile
- WHEN the pipeline processes it
- THEN the output is `истанбул` and contains no Latin letter

#### Scenario: Non-Latin diacritics stay intact

- GIVEN the input `Йогурт ёж` and the GigaEdge profile
- WHEN the pipeline processes it
- THEN the text is unchanged

### Requirement: Accented Latin letter-digit tokens

On a `Narrate` profile, the mixed-token phase SHALL also claim a token that
mixes an accented Latin letter run (precomposed or with combining marks) and
ASCII digits, including a capitalized word before digits (`Société2`) and
digit-leading forms (`1ère`, `2ème`). The Latin run SHALL be read through the same
folding English path and digit runs SHALL be narrated when digits are expanded,
so no raw Latin letter reaches an alphabet-gated engine. ASCII camelCase
identifiers SHALL keep their existing owner.

On a `Native` profile, the token SHALL remain unchanged and SHALL be annotated as
a code-identifier span.

#### Scenario: A French ordinal and a capitalized name with a digit are narrated

- GIVEN the inputs `1ère école` and `Société2` and the GigaEdge profile
- WHEN the pipeline processes them
- THEN they read `один ир екоул` and `сосит два`

#### Scenario: A digit-leading accented token is narrated

- GIVEN the input `2ème` and the GigaEdge profile
- WHEN the pipeline processes it
- THEN the output is `два им` and contains no Latin letter or ASCII digit

#### Scenario: Native route annotates the accented token

- GIVEN the input `Société2` and a profile that reads Latin natively
- WHEN the pipeline processes it
- THEN the text is unchanged and the token has a code-identifier span

### Requirement: A bare percent sign follows the units route

When units are expanded, the pipeline SHALL read a `%` that survived the numeric
layer, even without an attached number, as the word «процент». When units are
native, the pipeline SHALL leave the sign for the engine.

#### Scenario: A table heading reads the percent sign

- GIVEN the input `Владение техникой, % домохозяйств` and the GigaEdge profile
- WHEN the pipeline processes it
- THEN the output is `Владение техникой, процент домохозяйств`

#### Scenario: Native units keep the sign

- GIVEN the input `12.5%` and a profile with native digits and units
- WHEN the pipeline processes it
- THEN the output is unchanged

### Requirement: A digit run after a Cyrillic letter-hyphen

The numeric layer SHALL allow a digit run to start after a hyphen when the
character before the hyphen is Cyrillic. A Latin letter or underscore before the
hyphen SHALL keep the existing identifier guard.

#### Scenario: A year after a Cyrillic name is read

- GIVEN the input `Кимберли-1882, Иджора-1923` and the GigaEdge profile
- WHEN the pipeline processes it
- THEN the output is `Кимберли-тысяча восемьсот восемьдесят два,
  Иджора-тысяча девятьсот двадцать три` and contains no ASCII digit

#### Scenario: Latin identifier hyphen keeps its guard

- GIVEN the input `UTF-8 and GLM-5` and the GigaEdge profile
- WHEN the pipeline processes it
- THEN the output is `ю ти эф восемь энд джи эл эм пять`: the identifier
  route claims the tokens instead of the numeric layer claiming their digits

#### Scenario: Cyrillic name with a hyphenated year on the Native route

- GIVEN the input `Кимберли-1882` and a profile that keeps digits native
- WHEN the pipeline processes it
- THEN the digits stay unchanged for the engine
