## ADDED Requirements

### Requirement: Model inventory excludes Piper voices
The model dialog SHALL list only bundle-backed engines. It SHALL NOT show a Piper row or an expandable Piper voice list.

#### Scenario: inventory has no Piper row
- **WHEN** the user opens the model dialog
- **THEN** the listed rows are Silero Native, TeraTTSv2 and GigaEdge, with no Piper download or update controls
