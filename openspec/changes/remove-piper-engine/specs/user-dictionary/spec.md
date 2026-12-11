## ADDED Requirements

### Requirement: Dictionary scopes exclude Piper
The editor SHALL offer only the global scope and scopes for the remaining engines. A `piper` scope already present in a dictionary file SHALL be preserved but SHALL NOT be offered for new entries.

#### Scenario: legacy Piper scope is hidden
- **GIVEN** a dictionary file containing a `piper` scope
- **WHEN** the user opens the dictionary editor
- **THEN** the scope selector omits Piper and saving does not delete the stored legacy scope
