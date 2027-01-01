# Delta: logging

## MODIFIED Requirements

### Requirement: Diagnostic log file

The app SHALL write diagnostic logs to a per-user log directory via
`tauri-plugin-log`. Our code logs via `tracing`; since no tracing
subscriber is installed, the `tracing` crate's `log` feature SHALL be
enabled so tracing macros fall back to emitting `log` records, which the
plugin's global logger captures. The log directory is the Tauri per-app
log dir: `%LOCALAPPDATA%\com.ruvox.app\logs` on Windows,
`~/.local/share/com.ruvox.app/logs` on Linux, inside the app's
`Library/Logs` dir on macOS. This is a second data location, separate
from the storage root (see the storage spec). Debug builds SHALL also
log to stdout.

When `RUVOX_VARIANT` is set to a non-empty variant name, the active log
file SHALL be named `RuVox-<variant>.log` (the name sanitised to
`[A-Za-z0-9_-]`, at most 40 characters; archives are
`RuVox-<variant>_<date>.log`) so several concurrent dev instances remain
distinguishable; the startup record SHALL name the variant.

#### Scenario: Release build writes a log file

- GIVEN an installed release build of RuVox
- WHEN the app starts and synthesizes an entry
- THEN a log file in the log dir contains startup and engine-selection
  entries at info level or above

#### Scenario: Debug build logs to stdout

- GIVEN a debug build (`cargo tauri dev`)
- WHEN the app runs
- THEN log records are emitted to stdout as well as the log file

#### Scenario: Dev variant names its log file

- GIVEN the app started with `RUVOX_VARIANT=agent-foo`
- WHEN it writes a log record
- THEN the rotated log file name starts with `RuVox-agent-foo` and a
  startup record names the variant `agent-foo`