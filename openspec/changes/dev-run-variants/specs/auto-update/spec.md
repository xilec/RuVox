# Delta: auto-update

## MODIFIED Requirements

### Requirement: Update availability check

The application SHALL check for updates against GitHub releases using
tauri-plugin-updater on installs the updater can serve: Windows installs,
and Linux installs running from an AppImage. When an update is found, the
user SHALL be notified in the UI (Russian-language notification) and can
trigger the install; the startup check failure (e.g. offline) SHALL be
silent — no error dialogs for transient network problems. On installs the
updater cannot serve (Linux .deb/nix packages), the update check SHALL be
disabled entirely: no startup check, no update section in Settings, and no
error surfaced to the user.

A development variant (`RUVOX_DISABLE_UPDATER` set to any non-empty value
except `0`) SHALL disable the updater regardless of the install format,
so a test build never replaces itself with a release.

#### Scenario: Update available

- GIVEN a newer version is published on GitHub releases
- WHEN the app checks for updates on an install the updater serves
  (Windows, or Linux running from an AppImage)
- THEN the user is notified in Russian and can start the update

#### Scenario: Offline check

- GIVEN the machine has no network access
- WHEN the app checks for updates at startup
- THEN the check fails silently and the app continues normally

#### Scenario: Linux install without self-update support

- GIVEN the app is installed from a .deb package or via nix on Linux
- WHEN the app starts or the user opens Settings
- THEN no update check runs, no update section is shown, and no error is
  reported

#### Scenario: Development variant opt-out

- GIVEN the app started with `RUVOX_DISABLE_UPDATER=1`
- WHEN the frontend asks `updater_supported`
- THEN it returns `false`, no startup check runs, and Settings shows no
  update section