## REMOVED Requirements

### Requirement: Windows startup environment
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

### Requirement: Engines and helper subprocesses on Windows
**Reason**: Piper is no longer a selectable engine; its voice download still required network access and its signal score was the worst of all engines.
**Migration**: Existing history entries and dictionary scopes keep their legacy `piper` ids and audio; users choose a remaining engine for new synthesis.

## ADDED Requirements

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
