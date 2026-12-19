//! MPRIS v2 media player over D-Bus (Linux).
//!
//! Only the player methods needed for headset play/pause are exposed. The
//! published metadata is limited to title, length and track id.

use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::Mutex;
use zbus::fdo;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

use super::{MediaEvent, TrackSnapshot, status_name, track_path};
use tokio::sync::mpsc::UnboundedSender;

const OBJECT_PATH: &str = "/org/mpris/MediaPlayer2";
const NO_TRACK_PATH: &str = "/org/ruvox/Track/NoTrack";
const BUS_NAME_PREFIX: &str = "org.mpris.MediaPlayer2.ruvox.instance";

#[derive(Debug)]
struct MprisView {
    status: String,
    metadata: HashMap<String, OwnedValue>,
}

#[derive(Debug)]
struct MprisRoot;

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl MprisRoot {
    #[zbus(property)]
    fn identity(&self) -> String {
        "RuVox".to_owned()
    }

    #[zbus(property)]
    fn desktop_entry(&self) -> String {
        "com.ruvox.app".to_owned()
    }

    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        vec!["audio/ogg".to_owned(), "audio/x-wav".to_owned()]
    }

    #[zbus(property)]
    fn can_quit(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn can_raise(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }
}

struct MprisPlayerIface {
    view: Arc<Mutex<MprisView>>,
    events: UnboundedSender<MediaEvent>,
}

fn as_fdo(
    event: MediaEvent,
    result: Result<(), tokio::sync::mpsc::error::SendError<MediaEvent>>,
) -> fdo::Result<()> {
    result.map_err(|_| fdo::Error::Failed(format!("media task stopped before {event:?}")))
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl MprisPlayerIface {
    #[zbus(property)]
    fn playback_status(&self) -> String {
        self.view.lock().status.clone()
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        self.view.lock().metadata.clone()
    }

    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_stop(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn can_seek(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }

    fn play(&self) -> fdo::Result<()> {
        as_fdo(MediaEvent::Play, self.events.send(MediaEvent::Play))
    }

    fn pause(&self) -> fdo::Result<()> {
        as_fdo(MediaEvent::Pause, self.events.send(MediaEvent::Pause))
    }

    fn play_pause(&self) -> fdo::Result<()> {
        as_fdo(
            MediaEvent::PlayPause,
            self.events.send(MediaEvent::PlayPause),
        )
    }

    fn stop(&self) -> fdo::Result<()> {
        as_fdo(MediaEvent::Stop, self.events.send(MediaEvent::Stop))
    }
}

fn insert_value<T>(map: &mut HashMap<String, OwnedValue>, key: &str, value: T)
where
    T: Into<Value<'static>>,
{
    if let Ok(owned) = OwnedValue::try_from(value.into()) {
        map.insert(key.to_owned(), owned);
    }
}

fn metadata_map(snapshot: &TrackSnapshot) -> HashMap<String, OwnedValue> {
    let path = ObjectPath::try_from(track_path(&snapshot.track_id))
        .unwrap_or_else(|_| ObjectPath::try_from(NO_TRACK_PATH).expect("valid static path"));
    let mut map = HashMap::new();
    insert_value(&mut map, "mpris:trackid", path);
    if snapshot.has_track {
        insert_value(&mut map, "xesam:title", snapshot.title.clone());
        if snapshot.length_micros > 0 {
            insert_value(&mut map, "mpris:length", snapshot.length_micros);
        }
    }
    map
}

pub(crate) struct MprisBackend {
    connection: Option<zbus::Connection>,
    view: Arc<Mutex<MprisView>>,
}

impl MprisBackend {
    pub(crate) async fn start(events: UnboundedSender<MediaEvent>) -> Result<Self, zbus::Error> {
        let view = Arc::new(Mutex::new(MprisView {
            status: "Stopped".to_owned(),
            metadata: HashMap::new(),
        }));
        // The instance suffix lets a dev build and a released build coexist on
        // one D-Bus session instead of fighting over the same well-known name.
        let bus_name = format!("{BUS_NAME_PREFIX}{}", std::process::id());
        let connection = zbus::connection::Builder::session()?
            .name(bus_name)?
            .serve_at(OBJECT_PATH, MprisRoot)?
            .serve_at(
                OBJECT_PATH,
                MprisPlayerIface {
                    view: Arc::clone(&view),
                    events,
                },
            )?
            .build()
            .await?;
        Ok(Self {
            connection: Some(connection),
            view,
        })
    }

    pub(crate) async fn publish(&self, snapshot: &TrackSnapshot) -> Result<(), String> {
        let status = status_name(snapshot.has_track, snapshot.playing).to_owned();
        let metadata = metadata_map(snapshot);
        {
            let mut view = self.view.lock();
            view.status = status;
            view.metadata = metadata;
        }
        let connection = self
            .connection
            .as_ref()
            .ok_or_else(|| "media controls already detached".to_owned())?;
        let iface_ref = connection
            .object_server()
            .interface::<_, MprisPlayerIface>(OBJECT_PATH)
            .await
            .map_err(|error| error.to_string())?;
        let iface = iface_ref.get().await;
        iface
            .playback_status_changed(iface_ref.signal_emitter())
            .await
            .map_err(|error| error.to_string())?;
        iface
            .metadata_changed(iface_ref.signal_emitter())
            .await
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub(crate) fn detach(&mut self) {
        // Dropping the Connection releases the well-known name and stops the
        // object server; no await is needed here.
        self.connection.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media_controls::length_micros;

    #[test]
    fn metadata_contains_only_the_three_agreed_fields() {
        let snapshot = TrackSnapshot {
            track_id: "550e8400-e29b-41d4-a716-446655440000".to_owned(),
            title: "Пример".to_owned(),
            length_micros: length_micros(Some(1.5)),
            has_track: true,
            playing: true,
        };
        let map = metadata_map(&snapshot);
        assert_eq!(map.len(), 3);
        assert_eq!(
            map.get("xesam:title")
                .and_then(|v| v.downcast_ref::<&str>().ok()),
            Some("Пример")
        );
        assert_eq!(
            map.get("mpris:length")
                .and_then(|v| v.downcast_ref::<i64>().ok()),
            Some(1_500_000)
        );
    }

    #[test]
    fn metadata_without_track_has_no_title_or_length() {
        let map = metadata_map(&TrackSnapshot::default());
        assert!(map.contains_key("mpris:trackid"));
        assert!(!map.contains_key("xesam:title"));
        assert!(!map.contains_key("mpris:length"));
    }
}
