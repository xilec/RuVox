## ADDED Requirements

### Requirement: Engine selection excludes Piper
The Settings engine selector SHALL NOT offer Piper. A saved `engine: "piper"` SHALL be coerced to the first available engine in the order `teratts → gigaedge → silero_native`; `silero` SHALL be appended only in debug/dev builds where the `ttsd` sidecar exists, and SHALL NOT be a fallback candidate in release builds. A one-shot alert SHALL explain the coercion. The first-run bundle prompt SHALL offer only remaining bundle engines.

#### Scenario: legacy Piper config is coerced
- **GIVEN** the persisted config selects `piper`
- **WHEN** Settings loads
- **THEN** the selected engine is the first available engine in that order and a coercion alert is shown once

#### Scenario: debug fallback can use ttsd Silero
- **GIVEN** a debug/dev build where `teratts`, `gigaedge` and `silero_native` are unavailable but `silero` is available
- **WHEN** Settings loads with a saved `engine: "piper"`
- **THEN** the selected engine is `silero`

#### Scenario: release fallback never uses ttsd Silero
- **GIVEN** a release build where `silero` is the only available engine
- **WHEN** Settings loads with a saved `engine: "piper"`
- **THEN** no remaining engine is selected and the UI SHALL prompt to download a bundle instead of selecting `silero`

### Requirement: First-run prompt decline opens model downloads
The first-run prompt SHALL NOT offer a «Stay on Piper» action. Its secondary action SHALL close the prompt and open Settings with the «Модели и голоса» dialog. The decline SHALL NOT persist an engine change; the prompt SHALL reappear on the next launch while the default bundle is missing.

#### Scenario: user declines the first-run download
- **GIVEN** a fresh install with the default TeraTTSv2 bundle missing
- **WHEN** the user activates the secondary prompt action
- **THEN** the prompt closes, Settings opens with the model download dialog, and no engine config is persisted
