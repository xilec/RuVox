# Tasks

## 1. Startup recovery

- [x] 1.1 Turn `pending` / `processing` entries without a usable recording into
      `error` with «Синтез прерван при закрытии приложения» in
      `validate_entry_status`.
- [x] 1.2 Keep the `ready` → `pending` repair for inconsistent entries and the
      `ready` repair for entries whose audio file exists.

## 2. Tests

- [x] 2.1 Regression test for persisted `processing` and `pending` entries.
- [x] 2.2 Update the existing interrupted-synthesis and future-version tests.

## 3. Docs and archive

- [x] 3.1 `CHANGELOG.md` `[Unreleased]` Fixed entry.
- [x] 3.2 Validate and archive the change; sync the delta spec.
- [x] 3.3 Run `cargo fmt`, `cargo clippy -D warnings`, full `cargo test`.
