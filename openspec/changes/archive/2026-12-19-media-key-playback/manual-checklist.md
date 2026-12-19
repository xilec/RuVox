# Manual pass: media keys

Release-time gate. Unit tests cover the state machine; the OS integration must
be checked on a real desktop.

## Linux (GNOME/KDE, session D-Bus)

1. Start RuVox, synthesize/load an entry, start playback.
2. `playerctl -l` MUST list a player whose name contains `ruvox`.
3. `playerctl metadata` MUST show `xesam:title` (entry title),
   `mpris:length` in microseconds, and `mpris:trackid`.
4. `playerctl pause` then `playerctl play-pause` MUST pause/resume narration;
   the in-app play button and highlighted word MUST follow.
5. Press the headset play/pause button while another window has focus: same
   result as step 4.
6. Let the entry finish: `playerctl status` MUST become `Stopped`.
7. Press play again: the same entry MUST reload from the start and play.
8. Settings → Interface: uncheck "Управление воспроизведением с кнопок
   гарнитуры", save. `playerctl -l` MUST no longer list RuVox; the media key
   MUST do nothing. Re-check and save: registration MUST return.
9. With "Сворачивать в трей" enabled, close the window, press the headset play
   button: mpv MUST be recreated and narration MUST resume.

## Windows (10 1809+ / 11)

1. Start RuVox and play an entry; the system media flyout MUST show RuVox with
   the track title and duration.
2. With another window focused, press the headset play/pause button: narration
   MUST pause/resume (no window focus required).
3. Stop playback: the flyout status MUST become Stopped; pressing play MUST
   reload the entry and resume from the start.
4. Settings toggle off/on MUST detach/attach the SMTC session without restart.
5. Confirm the flyout app name (AppUserModelID `com.ruvox.app`); if it shows
   "Unknown app", record it as a separate installer issue rather than blocking
   this feature.

Record results in the release notes. If a step fails, add a GH issue with the
OS/desktop version and `playerctl`/flyout output before merging the release.
