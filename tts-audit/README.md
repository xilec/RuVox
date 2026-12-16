# tts-audit

A small probe binary for the normalization audit: it normalizes input text with
one engine profile and prints the normalized text and its spans. It depends on
the text and engine crates, not on the Tauri application, so the audit runs
without a desktop build.

Check: `cargo test -p tts-audit`.
