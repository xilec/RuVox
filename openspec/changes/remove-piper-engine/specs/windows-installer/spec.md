## ADDED Requirements

### Requirement: Installer without Piper phonemization resources
The NSIS installer SHALL NOT bundle `espeak-ng-data` for Piper. Uninstall cleanup SHALL NOT reference Piper-only resources.

#### Scenario: installer omits Piper resources
- **WHEN** the installer packages the application
- **THEN** no Piper phonemization directory is written and the remaining TTS resources are present
