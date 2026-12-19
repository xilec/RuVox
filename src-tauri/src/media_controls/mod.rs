//! System media controls (headset play/pause buttons).
//!
//! The platform service (MPRIS on Linux, SMTC on Windows) talks to the same
//! `PlayerBackend` as the in-app controls. A single background task owns the
//! registration and publishes snapshots of the player state, so end-of-file
//! handling and tray playback are reflected without touching the player.

#[cfg(target_os = "linux")]
mod mpris;
#[cfg(target_os = "windows")]
mod smtc;

use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tokio::sync::mpsc::{self, UnboundedSender};

use crate::player::{PlayerBackend, PlayerError};
use crate::storage::schema::TextEntry;
use crate::storage::service::StorageService;
use crate::storage::title::derive_title;

const POLL_INTERVAL: Duration = Duration::from_millis(250);
const NO_TITLE: &str = "Без названия";

/// Minimal metadata and playback state published to the OS media service.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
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

/// Title stored on the entry, with the same first-line fallback the UI uses.
pub fn title_for(entry: Option<&TextEntry>) -> String {
    match entry {
        Some(entry) => entry
            .title
            .as_deref()
            .filter(|title| !title.trim().is_empty())
            .map(str::to_owned)
            .or_else(|| derive_title(&entry.original_text))
            .unwrap_or_else(|| NO_TITLE.to_owned()),
        None => NO_TITLE.to_owned(),
    }
}

/// Apply an OS media control through the shared player. Player operations emit
/// the existing Tauri events, so the frontend state follows automatically.
fn control(player: &Arc<dyn PlayerBackend>, event: MediaEvent) -> Result<(), PlayerError> {
    match event {
        MediaEvent::Play => {
            if !player.is_playing() {
                player.play()?;
            }
        }
        MediaEvent::Pause => {
            if player.is_playing() {
                player.pause()?;
            }
        }
        MediaEvent::PlayPause => {
            if player.is_playing() {
                player.pause()?;
            } else if player.current_entry_id().is_some() {
                player.resume()?;
            } else {
                player.play()?;
            }
        }
        MediaEvent::Stop => player.stop()?,
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
enum Command {
    Start,
    Stop,
    Shutdown,
}

#[derive(Clone, Debug)]
struct TitleCache {
    entry_id: String,
    title: String,
}

fn snapshot(
    player: &Arc<dyn PlayerBackend>,
    storage: &Arc<StorageService>,
    cache: &mut Option<TitleCache>,
) -> TrackSnapshot {
    let Some(entry_id) = player.current_entry_id() else {
        *cache = None;
        return TrackSnapshot::default();
    };

    let title = match cache.as_ref() {
        Some(cached) if cached.entry_id == entry_id => cached.title.clone(),
        _ => {
            let entry = uuid::Uuid::parse_str(&entry_id)
                .ok()
                .and_then(|id| storage.get_entry(&id));
            let title = title_for(entry.as_ref());
            *cache = Some(TitleCache {
                entry_id: entry_id.clone(),
                title: title.clone(),
            });
            title
        }
    };

    let playing = player.is_playing();
    TrackSnapshot {
        track_id: entry_id,
        title,
        length_micros: length_micros(player.duration_sec()),
        playing,
        has_track: true,
    }
}

enum Platform {
    #[cfg(target_os = "linux")]
    Mpris(mpris::MprisBackend),
    #[cfg(target_os = "windows")]
    Smtc(smtc::SmtcBackend),
}

impl Platform {
    async fn start(
        player: Arc<dyn PlayerBackend>,
        hwnd: Option<u64>,
        events: UnboundedSender<MediaEvent>,
    ) -> Option<Self> {
        #[cfg(target_os = "linux")]
        {
            let _ = (hwnd, &events);
            match mpris::MprisBackend::start(Arc::clone(&player)).await {
                Ok(backend) => return Some(Self::Mpris(backend)),
                Err(error) => tracing::warn!("mpris: media controls unavailable: {error}"),
            }
        }
        #[cfg(target_os = "windows")]
        {
            match smtc::SmtcBackend::start(hwnd, Arc::clone(&player), events.clone()) {
                Ok(backend) => return Some(Self::Smtc(backend)),
                Err(error) => tracing::warn!("smtc: media controls unavailable: {error}"),
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            let _ = (player, hwnd, events);
        }
        None
    }

    async fn publish(&mut self, snapshot: &TrackSnapshot) -> Result<(), String> {
        match self {
            #[cfg(target_os = "linux")]
            Self::Mpris(backend) => backend.publish(snapshot).await,
            #[cfg(target_os = "windows")]
            Self::Smtc(backend) => backend.publish(snapshot),
        }
    }

    fn detach(&mut self) {
        match self {
            #[cfg(target_os = "linux")]
            Self::Mpris(backend) => backend.detach(),
            #[cfg(target_os = "windows")]
            Self::Smtc(backend) => backend.detach(),
        }
    }
}

/// Cloneable handle used by startup, settings and shutdown.
#[derive(Clone, Debug)]
pub struct MediaControls {
    commands: UnboundedSender<Command>,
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
            let mut platform: Option<Platform> = if enabled {
                Platform::start(Arc::clone(&player_for_task), hwnd, events.clone()).await
            } else {
                None
            };
            let mut last: Option<TrackSnapshot> = None;
            let mut cache = None;
            let mut tick = tokio::time::interval(POLL_INTERVAL);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

            loop {
                tokio::select! {
                    command = command_rx.recv() => {
                        match command {
                            Some(Command::Start) => {
                                if platform.is_none() {
                                    platform = Platform::start(
                                        Arc::clone(&player_for_task), hwnd, events.clone(),
                                    ).await;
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
                        if let Err(error) = control(&player_for_task, event) {
                            tracing::warn!("media control {:?} failed: {error}", event);
                        }
                    }
                    _ = tick.tick() => {
                        let Some(active) = platform.as_mut() else { continue };
                        let current = snapshot(&player_for_task, &storage_for_task, &mut cache);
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

        Self { commands }
    }

    /// Register with the platform media service. Idempotent.
    pub fn start(&self) {
        let _ = self.commands.send(Command::Start);
    }

    /// Release the platform registration. Idempotent.
    pub fn stop(&self) {
        let _ = self.commands.send(Command::Stop);
    }

    /// Release the registration before the application exits.
    pub fn shutdown(&self) {
        let _ = self.commands.send(Command::Shutdown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        use crate::test_support::FakePlayer;
        use std::path::Path;

        let fake = FakePlayer::new();
        fake.load(Path::new("entry.opus"), "entry-1".to_owned())
            .expect("fake load succeeds");
        let player: Arc<dyn PlayerBackend> = Arc::new(fake);

        control(&player, MediaEvent::PlayPause).expect("resume succeeds");
        assert!(player.is_playing());
        control(&player, MediaEvent::PlayPause).expect("pause succeeds");
        assert!(!player.is_playing());
    }

    #[test]
    fn play_and_stop_use_the_player_state() {
        use crate::test_support::FakePlayer;

        let fake = FakePlayer::new();
        let player: Arc<dyn PlayerBackend> = Arc::new(fake);
        control(&player, MediaEvent::Play).expect("play succeeds");
        assert!(player.is_playing());
        // Repeating Play on a running player is idempotent.
        control(&player, MediaEvent::Play).expect("second play succeeds");
        assert!(player.is_playing());
        control(&player, MediaEvent::Stop).expect("stop succeeds");
        assert!(!player.is_playing());
    }
}
