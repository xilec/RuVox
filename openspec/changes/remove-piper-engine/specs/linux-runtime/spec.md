## ADDED Requirements

### Requirement: Linux runtime without Piper resources
Bundled Linux packages SHALL NOT stage `espeak-ng-data` nor set `PIPER_ESPEAKNG_DATA_DIRECTORY`. ONNX runtime paths for the remaining engines SHALL be unchanged.

#### Scenario: clean Linux install starts
- **WHEN** a packaged Linux build starts with no Piper resources present
- **THEN** startup succeeds and the remaining engines resolve their ONNX resources normally
