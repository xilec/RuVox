## MODIFIED Requirements

### Requirement: mpv-backed playback engine

The system SHALL play entry audio through an mpv subprocess controlled via
`tauri-plugin-mpv`, started with `--no-video` and the `scaletempo2` audio
filter (pitch-correct speed scaling). Loading an entry SHALL NOT start
playback implicitly: `load` pauses immediately and an explicit `play` is
required. Every player command SHALL verify that the mpv instance is still
registered and that the player has not been marked destroyed before calling
the plugin; a missing instance MUST surface as a typed error, never as an
`unwrap()` panic. After the mpv subprocess has been destroyed (e.g. by a
hide-to-tray cycle), subsequent player commands MUST fail gracefully with a
typed error instead of panicking, and `ensure_mpv_alive` SHALL re-initialize
mpv on demand.

#### Scenario: Load then play

- GIVEN an entry with status `ready` and an existing audio file
- WHEN `play_entry` is invoked
- THEN the audio is loaded paused and playback starts only after `play`

#### Scenario: Command after mpv destruction

- GIVEN the mpv instance was destroyed while the window was hidden
- WHEN any playback command is invoked before re-initialization
- THEN the command returns an error and the application does not panic

#### Scenario: Instance removed from the plugin map

- GIVEN the plugin's instance map no longer contains the main mpv instance
- WHEN a player query or command runs
- THEN it returns a typed error without panicking and marks the player destroyed
