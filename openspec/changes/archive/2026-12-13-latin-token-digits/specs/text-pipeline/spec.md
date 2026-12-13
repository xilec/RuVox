## ADDED Requirements

### Requirement: A Latin token with a digit inside its letter run is read

The code-identifier phase SHALL read a Latin token that contains a run of
letters, a digit, and at least one letter after that digit. A token in all caps
SHALL be read through its lower-case form, so it keeps a word reading rather
than a letter-by-letter one.

#### Scenario: A model name with a digit inside

- GIVEN the input `Wav2Vec2`
- WHEN the pipeline processes it with the reference profile
- THEN the output reads «вав два век два» and contains no Latin letter

#### Scenario: An all-caps token keeps its word reading

- GIVEN the input `WAV2VEC`
- WHEN the pipeline processes it with the reference profile
- THEN the output reads «вав два век»

### Requirement: A dotted version after a name stays in the token

A hyphenated Latin token MAY carry a dotted numeric tail. The tail SHALL be read
as a number with the dot spoken as «точка», and the dot SHALL NOT be left for
the numeric phase.

#### Scenario: A model version at the end of a sentence

- GIVEN the input `GLM-5.3.`
- WHEN the pipeline processes it with the reference profile
- THEN the output reads «джи эл эм пять точка три.»
