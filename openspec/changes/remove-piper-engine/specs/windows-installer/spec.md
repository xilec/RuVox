## REMOVED Requirements

### Requirement: Bundled runtime resources
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

## ADDED Requirements

### Requirement: Installer without Piper phonemization resources
The NSIS installer SHALL NOT bundle `espeak-ng-data` for Piper. Uninstall cleanup SHALL NOT reference Piper-only resources.

#### Scenario: installer omits Piper resources
- **WHEN** the installer packages the application
- **THEN** no Piper phonemization directory is written and the remaining TTS resources are present

### Requirement: Bundled runtime resources (Piper retired)
The installed app directory SHALL contain: `mpv/` (mpv.exe, its DLLs, and
the mpv LICENSE file), `onnxruntime.dll` next to the app executable, and
`espeak-ng-data/`. Third-party binaries SHALL be downloaded at build time
from pinned URLs with sha256 verification. The ttsd Python sidecar SHALL
NOT be included.

#### Scenario: Playback without preinstalled mpv

- GIVEN a Windows machine without mpv in PATH
- WHEN the user plays a synthesized entry
- THEN the bundled mpv plays the audio

#### Scenario: No ttsd in the installation

- GIVEN an installed RuVox on Windows
- WHEN the installation directory is inspected
- THEN no Python/`uv`/ttsd components are present, and the Silero (ttsd)
  engine reports unavailable with a Russian reason
