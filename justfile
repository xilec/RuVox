# RuVox — task runner. Recipes assume the dev shell: run `nix develop` first,
# or one-shot from outside as `nix develop -c just <recipe>`.

# List available recipes
default:
    @just --list

# Install frontend deps
install:
    pnpm install

# Start the Tauri dev server
dev:
    pnpm tauri dev

# Start a dev variant with its own profile, port and app identity
# (name: [a-z][a-z0-9-]{0,30}; optional port: e.g. `just dev-variant foo 1445`)
dev-variant name *args:
    ./scripts/dev-variant.sh "{{name}}" {{args}}

# Run all tests (Rust + TS + Python)
test: test-rust test-silero-native test-contract test-engine test-normalize test-audit test-teratts test-gigaedge test-ts test-python

# Rust tests (incl. golden pipeline fixtures)
test-rust:
    cargo test --manifest-path src-tauri/Cargo.toml

# Shared text contract (profiles + chunker)
test-contract:
    cargo test --manifest-path tts-contract/Cargo.toml

# Shared engine contract: the streaming trait, shared types and the conformance suite
test-engine:
    cargo test --manifest-path tts-engine/Cargo.toml

# Text normalization: pipeline, user dictionary, reference profile
test-normalize:
    cargo test --manifest-path tts-normalize/Cargo.toml

# Normalization audit probe (engine profiles without the Tauri app)
test-audit:
    cargo test --manifest-path tts-audit/Cargo.toml

# silero-native engine tests
test-silero-native:
    cargo test --manifest-path silero-native/Cargo.toml

# TeraTTSv2 engine tests (bundle-gated tests skip without TERATTS_BUNDLE)
test-teratts:
    cargo test --manifest-path teratts/Cargo.toml

# GigaEdge engine tests (bundle-gated tests skip without GIGAEDGE_BUNDLE)
test-gigaedge:
    cargo test --manifest-path gigaedge/Cargo.toml

# TypeScript typecheck + unit tests
test-ts:
    pnpm typecheck
    pnpm test:unit

# ttsd pytest
test-python:
    bash -c "cd ttsd && uv run python -m pytest"

# Local pre-release E2E run: real app + bridge, Xvfb, headless Chrome,
# local channel fixture, all scenarios, then the HTML/LLM gallery.
e2e:
    node e2e/runner/run-all.mjs

# All static checks (fmt, clippy, deny, eslint, knip, typecheck, ruff)
lint:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets --all-features --no-deps -- -D warnings
    cargo deny --manifest-path src-tauri/Cargo.toml check
    pnpm lint
    pnpm knip
    pnpm typecheck
    bash -c "cd ttsd && uv run ruff check"

# Validate OpenSpec specs (specs only; in-flight changes are validated by their own cycle)
validate:
    pnpm dlx @fission-ai/openspec@1.6.0 validate --specs --strict

# Production build, slim (native ONNX engines)
build:
    nix build .#ruvox

# Production build, full (adds the Python Silero sidecar)
build-full:
    nix build .#ruvox-with-silero

# Draft release notes for the next release into tmp/release-notes-draft.md
# (workflow and ownership rules: docs/contributing.md, "Release notes & CHANGELOG").
release-notes:
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p tmp
    git cliff --config cliff.toml --unreleased --output tmp/release-notes-draft.md
    echo "Draft written to tmp/release-notes-draft.md:"
    cat tmp/release-notes-draft.md
