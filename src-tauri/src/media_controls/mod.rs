//! System media controls (headset play/pause buttons).
//!
//! The platform service (MPRIS on Linux, SMTC on Windows) forwards controls to
//! one background task. That task owns the shared player and storage, so a
//! media key follows the same reload rules as the in-app Play button and
//! playback state (including end-of-file) stays in one place.

#[cfg(target_os = "linux")]
mod mpris;
#[cfg(target_os = "windows")]
mod smtc;

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc::{self, UnboundedSender};

use crate::player::PlayerBackend;
use crate::storage::schema::TextEntry;
use crate::storage::service::StorageService;
use crate::storage::title::{NO_TITLE, display_title};

const POLL_INTERVAL: Duration = Duration::from_millis(250);

/// Windows AppUserModelID for the process and SMTC session. Matches the
/// bundle identifier and the AUMID the NSIS installer writes on the Start
/// Menu shortcut.
#[cfg(target_os = "windows")]
pub(crate) const APP_USER_MODEL_ID: &str = "com.ruvox.app";

/// WinRT `TimeSpan` counts 100-nanosecond ticks; the snapshot stores
/// microseconds (as MPRIS expects).
#[cfg(any(target_os = "windows", test))]
pub(crate) fn smtc_ticks(length_micros: i64) -> i64 {
    length_micros.max(0).saturating_mul(10)
}

/// Minimal metadata and playback state published to the OS media service.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackSnapshot {
    /// Stable per-entry id used to build the MPRIS object path.
    pub track_id: String,
    /// Display title; empty only when no track is loaded.
    pub title: String,
    /// Length in microseconds; zero means unknown.
    pub length_micros: i64,
    /// Whether audio is currently advancing.
    pub playing: bool,
    /// Whether an entry is loaded at all (distinguishes paused from stopped).
    pub has_track: bool,
}

/// A control activated by the OS. Only playback control is in scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaEvent {
    Play,
    Pause,
    PlayPause,
    Stop,
}

/// Convert microseconds from an optional duration in seconds.
///
/// Non-finite, zero and negative values produce `0` (no published length);
/// oversized values saturate instead of wrapping across `i64`.
pub fn length_micros(duration_sec: Option<f64>) -> i64 {
    match duration_sec {
        Some(seconds) if seconds.is_finite() && seconds > 0.0 => {
            let micros = (seconds * 1_000_000.0).round();
            if micros >= i64::MAX as f64 {
                i64::MAX
            } else {
                micros as i64
            }
        }
        _ => 0,
    }
}

/// D-Bus object path for a track. UUID hyphens are not valid path characters.
pub fn track_path(entry_id: &str) -> String {
    let sanitized: String = entry_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("/org/ruvox/Track/{sanitized}")
}

/// MPRIS `PlaybackStatus` / SMTC state name.
pub fn status_name(has_track: bool, playing: bool) -> &'static str {
    if !has_track {
        "Stopped"
    } else if playing {
        "Playing"
    } else {
        "Paused"
    }
}

/// Thin wrapper kept for the unit test; the single implementation lives in
/// the storage title module and is shared with `entry_display_title`.
pub fn title_for(entry: Option<&TextEntry>) -> String {
    display_title(entry)
}

/// State the publisher keeps alongside the player. mpv does not clear its
/// entry id on stop/EOF, so the transition is derived from the last observed
/// position; the previous id lets a media key reload the file after a stop or
/// after the window was hidden to the tray (mpv gets destroyed there).
#[derive(Debug, Default)]
struct MediaState {
    last_entry_id: Option<String>,
    last_position: Option<f64>,
    stopped: bool,
}

fn snapshot(
    player: &Arc<dyn PlayerBackend>,
    storage: &Arc<StorageService>,
    state: &mut MediaState,
) -> TrackSnapshot {
    let entry_id = player.current_entry_id();
    if entry_id != state.last_entry_id {
        state.last_entry_id = entry_id.clone();
        state.last_position = None;
        state.stopped = false;
    }

    let playing = player.is_playing();
    let position = player.position_sec();
    if playing || position.is_some() {
        state.stopped = false;
        state.last_position = position;
    } else if state.last_position.is_some() {
        // mpv keeps the entry id after EOF; a vanished position is the only
        // signal available without changing the player's event contract.
        state.stopped = true;
    }

    let Some(entry_id) = entry_id else {
        return TrackSnapshot::default();
    };
    let entry_id_uuid = uuid::Uuid::parse_str(&entry_id).ok();
    let title = entry_id_uuid
        .and_then(|id| storage.entry_display_title(&id))
        .unwrap_or_else(|| NO_TITLE.to_owned());
    TrackSnapshot {
        track_id: entry_id,
        title,
        length_micros: length_micros(player.duration_sec()),
        playing,
        has_track: !state.stopped,
    }
}

fn load_and_play(
    player: &Arc<dyn PlayerBackend>,
    storage: &Arc<StorageService>,
    entry_id: &str,
) -> Result<(), String> {
    let uuid = uuid::Uuid::parse_str(entry_id)
        .map_err(|error| format!("invalid entry id {entry_id}: {error}"))?;
    let path = storage
        .get_audio_path(&uuid)
        .ok_or_else(|| format!("audio missing for entry {entry_id}"))?;
    // Hiding to the tray destroys mpv in tauri-plugin-mpv's close handler.
    // Recreate it before loading, exactly as the tray's show path does.
    player
        .ensure_mpv_alive()
        .map_err(|error| error.to_string())?;
    player
        .load(&path, entry_id.to_owned())
        .map_err(|error| error.to_string())?;
    player.play().map_err(|error| error.to_string())
}

/// Apply an OS media control through the shared player. A finished track is
/// reloaded instead of unpausing an mpv instance that already closed the file.
fn control(
    player: &Arc<dyn PlayerBackend>,
    storage: &Arc<StorageService>,
    state: &mut MediaState,
    event: MediaEvent,
) -> Result<(), String> {
    player
        .ensure_mpv_alive()
        .map_err(|error| error.to_string())?;

    match event {
        MediaEvent::Play | MediaEvent::PlayPause => {
            if player.is_playing() {
                if event == MediaEvent::PlayPause {
                    player.pause().map_err(|error| error.to_string())?;
                }
                return Ok(());
            }

            let loaded = player
                .current_entry_id()
                .or_else(|| state.last_entry_id.clone());
            let Some(entry_id) = loaded else {
                return Err("no entry loaded".to_owned());
            };
            let can_resume = !state.stopped
                && player.current_entry_id().as_deref() == Some(entry_id.as_str())
                && player.position_sec().is_some();
            if can_resume {
                player.resume().map_err(|error| error.to_string())?;
            } else {
                load_and_play(player, storage, &entry_id)?;
                state.stopped = false;
                state.last_entry_id = Some(entry_id);
                state.last_position = None;
            }
        }
        MediaEvent::Pause => {
            if player.is_playing() {
                player.pause().map_err(|error| error.to_string())?;
            }
        }
        MediaEvent::Stop => {
            if let Some(entry_id) = player.current_entry_id() {
                state.last_entry_id = Some(entry_id);
            }
            state.stopped = true;
            player.stop().map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
enum Command {
    Start,
    Stop,
    Shutdown,
}

enum Platform {
    #[cfg(target_os = "linux")]
    Mpris(mpris::MprisBackend),
    #[cfg(target_os = "windows")]
    Smtc(smtc::SmtcBackend),
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    Noop,
}

impl Platform {
    async fn start(hwnd: Option<u64>, events: UnboundedSender<MediaEvent>) -> Option<Self> {
        #[cfg(target_os = "linux")]
        {
            let _ = hwnd;
            match mpris::MprisBackend::start(events).await {
                Ok(backend) => return Some(Self::Mpris(backend)),
                Err(error) => tracing::warn!("mpris: media controls unavailable: {error}"),
            }
        }
        #[cfg(target_os = "windows")]
        {
            match smtc::SmtcBackend::start(hwnd, events) {
                Ok(backend) => return Some(Self::Smtc(backend)),
                Err(error) => tracing::warn!("smtc: media controls unavailable: {error}"),
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            let _ = (hwnd, events);
            return Some(Self::Noop);
        }
        #[allow(unreachable_code)]
        None
    }

    async fn publish(&mut self, snapshot: &TrackSnapshot) -> Result<(), String> {
        match self {
            #[cfg(target_os = "linux")]
            Self::Mpris(backend) => backend.publish(snapshot).await,
            #[cfg(target_os = "windows")]
            Self::Smtc(backend) => backend.publish(snapshot),
            #[cfg(not(any(target_os = "linux", target_os = "windows")))]
            Self::Noop => Ok(()),
        }
    }

    fn detach(&mut self) {
        match self {
            #[cfg(target_os = "linux")]
            Self::Mpris(backend) => backend.detach(),
            #[cfg(target_os = "windows")]
            Self::Smtc(backend) => backend.detach(),
            #[cfg(not(any(target_os = "linux", target_os = "windows")))]
            Self::Noop => {}
        }
    }
}

/// Cloneable handle used by startup, settings and shutdown.
#[derive(Clone, Debug)]
pub struct MediaControls {
    commands: UnboundedSender<Command>,
    #[cfg(test)]
    pub(crate) observations: Arc<parking_lot::Mutex<Vec<&'static str>>>,
}

impl MediaControls {
    /// Spawn the background task and optionally register with the OS.
    pub fn spawn(
        player: Arc<dyn PlayerBackend>,
        storage: Arc<StorageService>,
        enabled: bool,
        hwnd: Option<u64>,
    ) -> Self {
        let (commands, mut command_rx) = mpsc::unbounded_channel::<Command>();
        let (events, mut event_rx) = mpsc::unbounded_channel::<MediaEvent>();
        let player_for_task = Arc::clone(&player);
        let storage_for_task = Arc::clone(&storage);

        tauri::async_runtime::spawn(async move {
            // Unit tests must never register on the developer's D-Bus
            // session; they observe the command, not the platform backend.
            let mut platform: Option<Platform> = if enabled && !cfg!(test) {
                Platform::start(hwnd, events.clone()).await
            } else {
                None
            };
            let mut last: Option<TrackSnapshot> = None;
            let mut state = MediaState::default();
            let mut tick = tokio::time::interval(POLL_INTERVAL);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

            loop {
                tokio::select! {
                    command = command_rx.recv() => {
                        match command {
                            Some(Command::Start) => {
                                if platform.is_none() && !cfg!(test) {
                                    platform = Platform::start(hwnd, events.clone()).await;
                                    last = None;
                                }
                            }
                            Some(Command::Stop) => {
                                if let Some(active) = platform.as_mut() {
                                    active.detach();
                                }
                                platform = None;
                                last = None;
                            }
                            Some(Command::Shutdown) | None => {
                                if let Some(active) = platform.as_mut() {
                                    active.detach();
                                }
                                break;
                            }
                        }
                    }
                    Some(event) = event_rx.recv() => {
                        if let Err(error) = control(
                            &player_for_task, &storage_for_task, &mut state, event,
                        ) {
                            tracing::warn!("media control {:?} failed: {error}", event);
                        }
                    }
                    _ = tick.tick() => {
                        let Some(active) = platform.as_mut() else { continue };
                        let current = snapshot(&player_for_task, &storage_for_task, &mut state);
                        if last.as_ref() == Some(&current) {
                            continue;
                        }
                        match active.publish(&current).await {
                            Ok(()) => last = Some(current),
                            Err(error) => tracing::warn!("media controls publish failed: {error}"),
                        }
                    }
                }
            }
        });

        Self {
            commands,
            #[cfg(test)]
            observations: Arc::new(parking_lot::Mutex::new(Vec::new())),
        }
    }

    /// Register with the platform media service. Idempotent; a repeated call
    /// retries after an earlier registration failure.
    pub fn start(&self) {
        #[cfg(test)]
        self.observations.lock().push("start");
        let _ = self.commands.send(Command::Start);
    }

    pub fn stop(&self) {
        #[cfg(test)]
        self.observations.lock().push("stop");
        let _ = self.commands.send(Command::Stop);
    }

    pub fn shutdown(&self) {
        #[cfg(test)]
        self.observations.lock().push("shutdown");
        let _ = self.commands.send(Command::Shutdown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::test_util::{make_ready_entry, make_service};
    use crate::test_support::FakePlayer;
    use std::path::Path;

    #[test]
    fn length_micros_converts_seconds_and_drops_invalid_values() {
        assert_eq!(length_micros(Some(12.5)), 12_500_000);
        assert_eq!(length_micros(Some(0.000001)), 1);
        assert_eq!(length_micros(None), 0);
        assert_eq!(length_micros(Some(0.0)), 0);
        assert_eq!(length_micros(Some(-1.0)), 0);
        assert_eq!(length_micros(Some(f64::NAN)), 0);
        assert_eq!(length_micros(Some(f64::INFINITY)), 0);
    }

    #[test]
    fn smtc_ticks_converts_microseconds_to_100ns_ticks() {
        assert_eq!(smtc_ticks(23_180_000), 231_800_000);
        assert_eq!(smtc_ticks(1), 10);
        assert_eq!(smtc_ticks(0), 0);
        assert_eq!(smtc_ticks(-5), 0);
        assert_eq!(smtc_ticks(i64::MAX), i64::MAX);
    }

    #[test]
    fn track_path_sanitizes_uuid_and_is_stable() {
        let id = "550e8400-e29b-41d4-a716-446655440000";
        let expected = "/org/ruvox/Track/550e8400_e29b_41d4_a716_446655440000";
        assert_eq!(track_path(id), expected);
        assert_eq!(track_path(id), expected);
    }

    #[test]
    fn status_name_distinguishes_stopped_paused_and_playing() {
        assert_eq!(status_name(false, false), "Stopped");
        assert_eq!(status_name(false, true), "Stopped");
        assert_eq!(status_name(true, false), "Paused");
        assert_eq!(status_name(true, true), "Playing");
    }

    #[test]
    fn title_for_uses_stored_title_then_derives_from_text() {
        let json = r#"{"id":"550e8400-e29b-41d4-a716-446655440000","original_text":"Первая строка\nВторая","status":"ready","created_at":"2026-02-15T11:46:51"}"#;
        let mut entry: TextEntry = serde_json::from_str(json).expect("minimal entry parses");
        entry.title = Some("Мой заголовок".to_owned());
        assert_eq!(title_for(Some(&entry)), "Мой заголовок");

        entry.title = None;
        assert_eq!(title_for(Some(&entry)), "Первая строка");
        assert_eq!(title_for(None), NO_TITLE);
    }

    #[test]
    fn play_pause_toggles_the_loaded_entry() {
        let (storage, _dir) = make_service();
        let storage: Arc<StorageService> = Arc::new(storage);
        let fake = FakePlayer::new();
        fake.load(Path::new("entry.opus"), "entry-1".to_owned())
            .expect("fake load succeeds");
        fake.script_positions([Some(1.0)]);
        let player: Arc<dyn PlayerBackend> = Arc::new(fake);
        let mut state = MediaState::default();

        control(&player, &storage, &mut state, MediaEvent::PlayPause).expect("resume succeeds");
        assert!(player.is_playing());
        control(&player, &storage, &mut state, MediaEvent::PlayPause).expect("pause succeeds");
        assert!(!player.is_playing());
    }

    #[test]
    fn play_and_stop_track_the_finished_state() {
        let (storage, _dir) = make_service();
        let storage: Arc<StorageService> = Arc::new(storage);
        let fake = FakePlayer::new();
        fake.load(Path::new("entry.opus"), "entry-1".to_owned())
            .expect("fake load succeeds");
        fake.script_positions([Some(1.0)]);
        let player: Arc<dyn PlayerBackend> = Arc::new(fake);
        let mut state = MediaState::default();

        control(&player, &storage, &mut state, MediaEvent::Play).expect("play succeeds");
        assert!(player.is_playing());
        control(&player, &storage, &mut state, MediaEvent::Stop).expect("stop succeeds");
        assert!(state.stopped);
        assert!(!player.is_playing());
    }

    #[test]
    fn snapshot_reports_stopped_after_the_position_disappears() {
        let (storage, _dir) = make_service();
        let storage: Arc<StorageService> = Arc::new(storage);
        let fake = FakePlayer::new();
        fake.load(Path::new("entry.opus"), "entry-1".to_owned())
            .expect("fake load succeeds");
        fake.script_positions([Some(4.0), None]);
        let player: Arc<dyn PlayerBackend> = Arc::new(fake);
        let mut state = MediaState::default();

        let playing = snapshot(&player, &storage, &mut state);
        assert!(playing.has_track);
        let after_eof = snapshot(&player, &storage, &mut state);
        assert!(!after_eof.has_track);
        assert_eq!(
            status_name(after_eof.has_track, after_eof.playing),
            "Stopped"
        );
    }

    #[test]
    fn play_reloads_the_audio_after_a_stopped_track() {
        let (storage, _dir) = make_service();
        let id = make_ready_entry(&storage, 16, 0).to_string();
        let storage: Arc<StorageService> = Arc::new(storage);
        let fake = FakePlayer::new();
        fake.load(Path::new("old.opus"), id.clone())
            .expect("fake load succeeds");
        let player: Arc<dyn PlayerBackend> = Arc::new(fake);
        let mut state = MediaState {
            last_entry_id: Some(id.clone()),
            last_position: Some(1.0),
            stopped: true,
        };

        control(&player, &storage, &mut state, MediaEvent::Play).expect("reload succeeds");
        assert!(!state.stopped);
        assert_eq!(player.current_entry_id().as_deref(), Some(id.as_str()));
        assert!(player.is_playing());
    }

    #[test]
    fn play_after_a_stopped_track_without_audio_is_rejected() {
        let (storage, _dir) = make_service();
        let storage: Arc<StorageService> = Arc::new(storage);
        let id = "550e8400-e29b-41d4-a716-446655440000".to_owned();
        let player: Arc<dyn PlayerBackend> = Arc::new(FakePlayer::new());
        let mut state = MediaState {
            last_entry_id: Some(id.clone()),
            last_position: Some(1.0),
            stopped: true,
        };

        let error = control(&player, &storage, &mut state, MediaEvent::Play)
            .expect_err("missing audio is reported");
        assert!(error.contains("audio missing"), "got: {error}");
        assert!(state.stopped);
    }

    #[test]
    fn snapshot_clears_stopped_when_the_same_entry_starts_playing() {
        let (storage, _dir) = make_service();
        let storage: Arc<StorageService> = Arc::new(storage);
        let id = "550e8400-e29b-41d4-a716-446655440000".to_owned();
        let fake = FakePlayer::new();
        fake.load(Path::new("entry.opus"), id.clone())
            .expect("fake load succeeds");
        fake.play().expect("fake play succeeds");
        fake.script_positions([Some(0.5)]);
        let player: Arc<dyn PlayerBackend> = Arc::new(fake);
        let mut state = MediaState {
            last_entry_id: Some(id),
            last_position: Some(1.0),
            stopped: true,
        };

        let current = snapshot(&player, &storage, &mut state);
        assert!(!state.stopped);
        assert!(current.has_track);
        assert!(current.playing);
    }
}
