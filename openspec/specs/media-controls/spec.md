# Media Controls Specification

## Purpose

Registers RuVox with the desktop media service so headset play/pause buttons control narration on Linux (MPRIS) and Windows (SMTC).
## Requirements
### Requirement: System media player registration

When `media_keys_enabled` is true, the system SHALL register RuVox as a media
player with the desktop media service: MPRIS over D-Bus on Linux and System
Media Transport Controls (SMTC) on Windows. Registration SHALL follow the
active player state without requiring the main window to be focused and SHALL
be released when the setting is turned off or the application exits. Other
platforms SHALL use a no-op implementation.

#### Scenario: Headset play button on Linux

- GIVEN an entry is loaded and paused and the RuVox window is not focused
- WHEN the desktop environment routes the headset play button to MPRIS
- THEN RuVox's `Play`/`PlayPause` handler resumes the same player used by the in-app button
- AND the existing `playback_started` event is emitted by the player

#### Scenario: Headset pause button on Windows

- GIVEN an entry is playing and the RuVox window is not focused
- WHEN the Windows media control sends a pause button event to the SMTC session
- THEN RuVox pauses the same player used by the in-app button
- AND the existing `playback_paused` event is emitted by the player

#### Scenario: Registration disabled

- GIVEN `media_keys_enabled` is false
- WHEN the application starts or the setting is turned off at runtime
- THEN no MPRIS name is owned and no SMTC session is registered

### Requirement: Media control state and metadata

The registered media player SHALL publish `PlaybackStatus` (`Playing`,
`Paused`, `Stopped`) from the player's current state and SHALL publish minimal
track metadata: `xesam:title` from the active entry's `title` (falling back to
the first line of its text), `mpris:length` from its `duration_sec` in
microseconds, and `mpris:trackid` as a stable D-Bus object path derived from
the entry id. No artwork, artist, album, URL, lyrics or track list SHALL be
published. State SHALL be refreshed after every player state change, including
end-of-file detection performed by the position emitter. On Windows the SMTC
timeline end SHALL equal the track duration, converting the snapshot's
microseconds to WinRT `TimeSpan` 100-nanosecond ticks. When mpv is destroyed by
closing the window into the tray, the published status SHALL NOT remain
`Playing`.

#### Scenario: Track becomes active

- GIVEN an entry with a title and a duration of 12.5 seconds is loaded
- WHEN the media controls refresh
- THEN the published metadata contains that title, a length of 12,500,000 microseconds
- AND a track id that is stable for the same entry id

#### Scenario: Entry has no explicit title

- GIVEN an entry whose `title` is absent and whose text starts with "Привет, мир"
- WHEN the media controls build the metadata
- THEN `xesam:title` is the derived first-line title

#### Scenario: Playback ends by end-of-file

- GIVEN an entry is playing and the position emitter detects the end of the file
- WHEN the media controls refresh
- THEN `PlaybackStatus` becomes `Stopped` without any command from the frontend

#### Scenario: Unknown duration

- GIVEN a loaded entry has no known `duration_sec`
- WHEN the media controls build the metadata
- THEN no length is published and the title and track id are still published

#### Scenario: SMTC timeline uses 100-nanosecond ticks

- GIVEN a loaded entry has a duration of 23,180,000 microseconds
- WHEN the Windows SMTC backend publishes the timeline
- THEN the timeline end is 231,800,000 WinRT `TimeSpan` ticks (23.18 seconds), not 2,318 milliseconds

### Requirement: Media control failure tolerance

Failure to reach the platform media service SHALL NOT prevent playback or
startup. Startup SHALL log a warning and continue without media controls; a
runtime toggle SHALL be able to retry registration after a failure.

#### Scenario: No D-Bus session

- GIVEN the feature is enabled on Linux but no D-Bus session bus is available
- WHEN the application starts
- THEN the application starts normally with a warning in the log
- AND all existing playback commands still work

### Requirement: Media key after a finished track

When a track has ended or mpv was destroyed by hiding the window to the tray,
a media play/pause key SHALL recreate the player if needed and reload the
last entry's audio before playing. It SHALL NOT report playback while mpv has
no loaded file.

#### Scenario: Play after end-of-file

- GIVEN the narration reached the end of the file and the status is `Stopped`
- WHEN the headset play button is pressed
- THEN RuVox reloads the entry's audio and starts playback
- AND the status becomes `Playing`

#### Scenario: Play while hidden to the tray

- GIVEN the window was hidden to the tray and mpv was destroyed
- WHEN the headset play button is pressed
- THEN RuVox recreates mpv, reloads the entry's audio and starts playback

### Requirement: Windows media session identity

On Windows the application SHALL set its process AppUserModelID to the bundle
identifier `com.ruvox.app` before creating its windows, matching the AUMID the
NSIS installer writes onto the Start Menu shortcut. The SMTC session SHALL
report that AppUserModelID and the system media flyout SHALL show the RuVox
application name instead of the executable file name.

#### Scenario: Media flyout names the app

- GIVEN RuVox is installed and running on Windows with a track loaded
- WHEN the system media flyout is opened
- THEN the SMTC `SourceAppUserModelId` is `com.ruvox.app`
- AND the flyout shows RuVox as the app name, not `ruvox-tauri.exe`

### Requirement: Media control status after mpv is destroyed

When closing the window into the tray destroys mpv, the media controls SHALL
stop reporting `Playing` while retaining the last entry id so a subsequent
play/pause key reloads that entry.

#### Scenario: Playing stops while hidden to tray

- GIVEN an entry is playing and the user closes the window into the tray
- WHEN the media controls refresh
- THEN the published status is not `Playing`
- AND pressing the headset play/pause key recreates mpv and replays the entry

