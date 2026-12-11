## REMOVED Requirements

### Requirement: Linux startup environment for bundled TTS resources
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

## ADDED Requirements

### Requirement: Linux runtime without Piper resources
Bundled Linux packages SHALL NOT stage `espeak-ng-data` nor set `PIPER_ESPEAKNG_DATA_DIRECTORY`. ONNX runtime paths for the remaining engines SHALL be unchanged.

#### Scenario: clean Linux install starts
- **WHEN** a packaged Linux build starts with no Piper resources present
- **THEN** startup succeeds and the remaining engines resolve their ONNX resources normally

### Requirement: Linux startup environment for bundled TTS resources (Piper retired)
On Linux, before any worker threads or TTS engines are initialized, the
startup sequence SHALL locate bundled runtime resources and, when found, set
the corresponding process environment variables:

- `libonnxruntime.so` (Silero Native ONNX Runtime dylib) → `ORT_DYLIB_PATH`

The lookup SHALL examine the executable's own directory, its parent directory,
and the sibling product directories under the parent's `lib/` directory. The
application's own product directory (`RuVox`) SHALL be tried before any
wildcard match over siblings, so another product's files can never shadow the
bundled resources. A candidate that exists but is a zero-byte placeholder
SHALL be rejected.

Pre-existing values of these variables in the process environment SHALL NOT
be overridden (a nix wrapper or the user keeps priority). If no bundled
resources are found — e.g. a dev build run via `cargo tauri dev` — startup
MUST proceed unchanged with the variables left unset.

#### Scenario: Own product dir wins over sibling products

- GIVEN `lib/RuVox/espeak-ng-data` and `lib/<Other>/espeak-ng-data` both exist
  next to the executable
- WHEN the startup lookup resolves the bundled data directory
- THEN the `RuVox` copy is selected regardless of alphabetical order

#### Scenario: Dev build without bundles starts normally

- GIVEN the app runs from a dev checkout without any bundled resource
  directories
- WHEN the application starts
- THEN neither variable is set and engine selection behaves as before this
  capability existed
