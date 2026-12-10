//! Writes `manifest.json` for an installed voice bundle directory.
//!
//! Usage:
//!
//! ```text
//! cargo run -p piper-engine --example write_manifest -- <voice_dir> <voice_id> <file>...
//! ```
//!
//! The application writes the manifest when it downloads a voice and backfills
//! one for installs that predate the format; this example does the same for a
//! hand-installed bundle (a maintainer checkout, a test fixture).

use std::path::PathBuf;
use std::process::ExitCode;

use piper_engine::manifest::Manifest;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let (Some(dir), Some(voice_id)) = (args.next(), args.next()) else {
        eprintln!("usage: write_manifest <voice_dir> <voice_id> <file>...");
        return ExitCode::FAILURE;
    };
    let files: Vec<String> = args.collect();
    if files.is_empty() {
        eprintln!("usage: write_manifest <voice_dir> <voice_id> <file>...");
        return ExitCode::FAILURE;
    }
    let dir = PathBuf::from(dir);
    match Manifest::build(&voice_id, &dir, &files).and_then(|manifest| manifest.write(&dir)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("cannot write the manifest: {error}");
            ExitCode::FAILURE
        }
    }
}
