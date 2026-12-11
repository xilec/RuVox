## ADDED Requirements

### Requirement: Model rate is authoritative without Piper comparison
The TeraTTSv2 adapter SHALL take its sample rate from the bundle manifest. Its requirements SHALL NOT refer to Piper as a comparison engine.

#### Scenario: manifest rate is used
- **WHEN** TeraTTSv2 loads a bundle with a declared sample rate
- **THEN** that rate is used without consulting a Piper profile or configuration field
