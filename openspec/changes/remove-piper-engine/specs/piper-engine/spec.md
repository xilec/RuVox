## REMOVED Requirements

### Requirement: Bounded chunking by the engine's declared limit
**Reason**: Piper is no longer a selectable engine; its voice files still required a download and its signal score was the worst of all engines.
**Migration**: Existing entries keep their audio and legacy engine id; users choose a remaining engine for new synthesis.

### Requirement: Paragraph pauses by the engine's declared silence
**Reason**: Piper is no longer a selectable engine; its voice files still required a download and its signal score was the worst of all engines.
**Migration**: Existing entries keep their audio and legacy engine id; users choose a remaining engine for new synthesis.

### Requirement: Chunked word timestamps
**Reason**: Piper is no longer a selectable engine; its voice files still required a download and its signal score was the worst of all engines.
**Migration**: Existing entries keep their audio and legacy engine id; users choose a remaining engine for new synthesis.

### Requirement: Cancellation between chunks
**Reason**: Piper is no longer a selectable engine; its voice files still required a download and its signal score was the worst of all engines.
**Migration**: Existing entries keep their audio and legacy engine id; users choose a remaining engine for new synthesis.

### Requirement: Voice bundle format and verification
**Reason**: Piper is no longer a selectable engine; its voice files still required a download and its signal score was the worst of all engines.
**Migration**: Existing entries keep their audio and legacy engine id; users choose a remaining engine for new synthesis.

### Requirement: Shared streaming contract
**Reason**: Piper is no longer a selectable engine; its voice files still required a download and its signal score was the worst of all engines.
**Migration**: Existing entries keep their audio and legacy engine id; users choose a remaining engine for new synthesis.

### Requirement: Chunk progress reporting
**Reason**: Piper is no longer a selectable engine; its voice files still required a download and its signal score was the worst of all engines.
**Migration**: Existing entries keep their audio and legacy engine id; users choose a remaining engine for new synthesis.

## ADDED Requirements

### Requirement: Retired Piper source is unbuilt
The `piper-engine/` directory SHALL remain in the repository as reference source but SHALL NOT be a Cargo workspace member or a dependency of the application. Its code SHALL NOT be built or loaded by RuVox.

#### Scenario: workspace excludes the retired crate
- **WHEN** `cargo metadata` is run on the workspace
- **THEN** no `piper-engine` package is a workspace member or a reachable dependency of `src-tauri`
