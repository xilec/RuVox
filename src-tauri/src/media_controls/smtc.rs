//! System Media Transport Controls (Windows).
//!
//! RuVox is a Win32 app, so SMTC is attached to the main window through
//! `ISystemMediaTransportControlsInterop::GetForWindow`. Button events arrive
//! on a WinRT thread and are forwarded to the media task's channel; all SMTC
//! objects are touched only from that task.

use tokio::sync::mpsc::UnboundedSender;
use windows::Foundation::{TimeSpan, TypedEventHandler};
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
    SystemMediaTransportControlsTimelineProperties,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::core::HSTRING;

use super::{APP_USER_MODEL_ID, MediaEvent, TrackSnapshot, smtc_ticks, status_name};

pub(crate) struct SmtcBackend {
    controls: SystemMediaTransportControls,
    timeline: SystemMediaTransportControlsTimelineProperties,
    button_token: i64,
}

// WinRT media objects are agile; they are created and used from the single
// media task, and the ButtonPressed handler only forwards an enum to its
// channel. This impl is what lets that task own the backend.
unsafe impl Send for SmtcBackend {}

fn win_error(error: windows::core::Error) -> String {
    error.to_string()
}

fn button_event(button: SystemMediaTransportControlsButton) -> Option<MediaEvent> {
    match button {
        SystemMediaTransportControlsButton::Play => Some(MediaEvent::Play),
        SystemMediaTransportControlsButton::Pause => Some(MediaEvent::Pause),
        SystemMediaTransportControlsButton::Stop => Some(MediaEvent::Stop),
        _ => None,
    }
}

impl SmtcBackend {
    pub(crate) fn start(
        hwnd: Option<u64>,
        events: UnboundedSender<MediaEvent>,
    ) -> Result<Self, String> {
        let handle = hwnd.ok_or_else(|| "SMTC requires the main window handle".to_owned())?;
        let interop = windows::core::factory::<
            SystemMediaTransportControls,
            ISystemMediaTransportControlsInterop,
        >()
        .map_err(win_error)?;
        let controls: SystemMediaTransportControls =
            unsafe { interop.GetForWindow(HWND(handle as usize as *mut core::ffi::c_void)) }
                .map_err(win_error)?;

        let display = controls.DisplayUpdater().map_err(win_error)?;
        display
            .SetType(MediaPlaybackType::Music)
            .map_err(win_error)?;
        display
            .SetAppMediaId(&HSTRING::from(APP_USER_MODEL_ID))
            .map_err(win_error)?;

        controls.SetIsEnabled(true).map_err(win_error)?;
        controls.SetIsPlayEnabled(true).map_err(win_error)?;
        controls.SetIsPauseEnabled(true).map_err(win_error)?;
        controls.SetIsStopEnabled(true).map_err(win_error)?;
        controls.SetIsNextEnabled(false).map_err(win_error)?;
        controls.SetIsPreviousEnabled(false).map_err(win_error)?;

        let button_token = controls
            .ButtonPressed(&TypedEventHandler::new(
                move |_: windows::core::Ref<SystemMediaTransportControls>,
                      args: windows::core::Ref<
                    SystemMediaTransportControlsButtonPressedEventArgs,
                >| {
                    if let Some(args) = args.as_ref()
                        && let Ok(button) = args.Button()
                        && let Some(event) = button_event(button)
                    {
                        let _ = events.send(event);
                    }
                    Ok(())
                },
            ))
            .map_err(win_error)?;

        Ok(Self {
            controls,
            timeline: SystemMediaTransportControlsTimelineProperties::new().map_err(win_error)?,
            button_token,
        })
    }

    pub(crate) fn publish(&self, snapshot: &TrackSnapshot) -> Result<(), String> {
        let status = match status_name(snapshot.has_track, snapshot.playing) {
            "Playing" => MediaPlaybackStatus::Playing,
            "Paused" => MediaPlaybackStatus::Paused,
            _ => MediaPlaybackStatus::Stopped,
        };

        let display = self.controls.DisplayUpdater().map_err(win_error)?;
        display
            .MusicProperties()
            .map_err(win_error)?
            .SetTitle(&HSTRING::from(snapshot.title.as_str()))
            .map_err(win_error)?;
        display.Update().map_err(win_error)?;

        self.timeline
            .SetStartTime(TimeSpan { Duration: 0 })
            .map_err(win_error)?;
        self.timeline
            .SetEndTime(TimeSpan {
                Duration: smtc_ticks(snapshot.length_micros),
            })
            .map_err(win_error)?;
        self.timeline
            .SetPosition(TimeSpan { Duration: 0 })
            .map_err(win_error)?;
        self.controls
            .UpdateTimelineProperties(&self.timeline)
            .map_err(win_error)?;
        self.controls.SetPlaybackStatus(status).map_err(win_error)?;
        Ok(())
    }

    pub(crate) fn detach(&mut self) {
        let _ = self.controls.RemoveButtonPressed(self.button_token);
        let _ = self.controls.SetIsEnabled(false);
    }
}
