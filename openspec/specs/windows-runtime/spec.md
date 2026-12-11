# windows-runtime Specification

## Purpose

Defines how the backend adapts to Windows at runtime: startup environment,
per-OS subprocess cleanup semantics, and which engines and helper
subprocesses exist on Windows.
## Requirements
### Requirement: Per-OS subprocess cleanup

Orphan mpv reaping based on `/tmp` socket names and `/proc` inspection
SHALL run on Unix platforms only. On Windows the application MUST NOT
attempt `/proc`-based reaping (tauri-plugin-mpv uses named pipes there),
and startup MUST NOT fail due to the absence of that cleanup.

#### Scenario: Windows startup without reaping

- GIVEN the app runs on Windows
- WHEN the application starts
- THEN no orphan-mpv reaping is attempted and startup proceeds normally

### Requirement: Windows runtime without Piper environment
Windows startup SHALL NOT set `PIPER_ESPEAKNG_DATA_DIRECTORY`. The advertised engine set SHALL contain the remaining engines only.

#### Scenario: Windows startup does not configure Piper
- **WHEN** the Windows application starts
- **THEN** no Piper phonemization environment variable is set and no Piper synthesis path is reachable

### Requirement: Windows startup environment (Piper retired)
The requirement SHALL apply to the remaining selectable engines only; legacy `piper` values are read-only and never selectable.

#### Scenario: no Piper path remains
- **WHEN** this capability is used after Piper removal
- **THEN** only the remaining engines are selectable and legacy `piper` values are read-only

### Requirement: Engines and helper subprocesses on Windows (Piper retired)
engines. The ttsd (Python/`uv`) subprocess SHALL NOT be required or
bundled on Windows, and no Windows code path SHALL assume `uv` is
installed.

#### Scenario: no Piper path remains
- **WHEN** this capability is used after Piper removal
- **THEN** only the remaining engines are selectable and legacy `piper` values are read-only

