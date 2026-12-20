## 1. Behavior locks

- [x] 1.1 Add a unit test for the SMTC microseconds-to-100ns-ticks conversion
  (including zero, negative and saturation).
- [x] 1.2 Add a unit test that marking the player destroyed stops `is_playing`
  while preserving the loaded entry id used by the media reload path, and that
  player commands return a typed error once destroyed.

## 2. Fixes

- [x] 2.1 Guard player mpv calls with an instance-map check and a lifecycle gate;
  remove the ineffective `catch_unwind`; mark destroyed and destroy the instance
  synchronously before the mpv plugin's close handler.
- [x] 2.2 Convert SMTC timeline duration to 100-nanosecond ticks.
- [x] 2.3 Set the Windows process AppUserModelID to `com.ruvox.app` before app
  construction and share the constant with SMTC metadata.

## 3. Documentation

- [x] 3.1 Add `CHANGELOG.md` entries under the 0.8.0 Fixed section for the
  media-key crash, SMTC duration, and flyout app name. The 0.8.0 tag and draft
  release are unpublished and get recreated for this build (4.4), so the fixes
  belong in 0.8.0 rather than a new `[Unreleased]` section.

## 4. Validation

- [x] 4.1 `nix develop -c just lint` and targeted Rust tests green.
- [x] 4.2 `nix develop -c pnpm dlx @fission-ai/openspec@1.6.0 validate
  media-controls-release-fixes --strict` green.
- [ ] 4.3 Run the reviewer pass and fold findings.
- [ ] 4.4 Rebuild v0.8.0 draft release and re-run the Windows VM smoke steps
  for close-to-tray, SMTC duration/name, uninstall.
- [ ] 4.5 Archive the change and sync the delta specs.
