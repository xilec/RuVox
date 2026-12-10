# src-tauri

Rust backend of the RuVox desktop app and the Tauri 2 shell that hosts the
React frontend: text normalization, the TTS engines, storage, audio and the
command surface the UI talks to.

## Checks

Inside the dev shell (`nix develop`):

```bash
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --no-deps -- -D warnings
```

## Where the details live

- Behavior: `openspec/specs/` (`text-pipeline`, `position-mapping`,
  `word-highlight`, `storage`, `ttsd-protocol`, `piper-engine`,
  `silero-native-engine`, `text-chunking`).
- Layout, toolchain, commands: `AGENTS.md` and `docs/development.md`.
- Per-engine text decisions: each engine declares its profile next to its text
  code (`piper-engine/src/profile.rs` and `src/tts/silero/profile.rs` for the
  engines driven from this crate); `src/tts/profiles.rs` is the registry, and
  the contract types come from the `tts-contract` crate.

## License

GPL-3.0-only, same as the repository.
