//! Command-orchestration tests (issue #104) on the `MockRuntime` harness
//! (`crate::test_support`): real command handlers against a managed
//! [`AppState`] with real storage (TempDir), a stub TTS engine, and a
//! fake player. Background synthesis runs in spawned tasks, so state
//! transitions are awaited with `wait_until` instead of being assumed.

use super::synthesis::*;
use super::*;
use crate::player::PlayerBackend;
use crate::test_support::{
    PlayerCall, TestApp, build_test_app, build_test_app_with_kind, record_events, wait_until,
};
use crate::tts::engine::EngineKind;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(5);

/// Absolute path of the storage audio directory for this test app.
fn audio_dir(t: &TestApp) -> PathBuf {
    t.state().storage.data_dir().join("audio")
}

/// Parse the id string returned by the commands into the storage UUID.
fn entry_uuid(id: &str) -> uuid::Uuid {
    id.parse().unwrap()
}

/// Paths of an entry's audio file and timestamps sidecar in the storage
/// audio directory. The stub engine writes a well-formed WAV, so the Opus
/// transcode succeeds and the stored file is `{uuid}.opus`.
fn audio_paths(t: &TestApp, uuid: &uuid::Uuid) -> (PathBuf, PathBuf) {
    let dir = audio_dir(t);
    (
        dir.join(format!("{uuid}.opus")),
        dir.join(format!("{uuid}.timestamps.json")),
    )
}

/// Wait until the entry reaches `status` in storage.
async fn wait_entry_status(t: &TestApp, uuid: &uuid::Uuid, status: EntryStatus) {
    wait_until(&format!("entry status {status:?}"), TIMEOUT, || {
        t.state()
            .storage
            .get_entry(uuid)
            .is_some_and(|e| e.status == status)
    })
    .await;
}

/// Wait for an `entry_updated` payload accepted by `matches` and return it.
///
/// Polling keeps the assertion free of the dispatch race: `App::emit` normally
/// reaches mock-runtime listeners synchronously, but dispatch can land a moment
/// after the command resolves on a loaded CI runner. The payload is selected by
/// content, not by position: the synthesis worker reads the entry and only then
/// emits it, so an edit landing in that window makes the stale payload the last
/// one delivered — after the event the command under test caused.
async fn wait_entry_updated_matching(
    log: &crate::test_support::EventLog,
    matches: impl Fn(&serde_json::Value) -> bool,
) -> serde_json::Value {
    wait_until("matching entry_updated event", TIMEOUT, || {
        log.lock()
            .unwrap()
            .iter()
            .any(|(name, payload)| name == "entry_updated" && matches(payload))
    })
    .await;
    let log = log.lock().unwrap();
    log.iter()
        .find(|(name, payload)| name == "entry_updated" && matches(payload))
        .map(|(_, payload)| payload.clone())
        .expect("wait_until observed a matching entry_updated")
}

/// Add an entry through the real ingestion command and wait until the
/// background synthesis (StubEngine) has marked it `ready`.
async fn add_ready_entry(t: &TestApp) -> String {
    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "текст для озвучки".to_string(),
        false,
        None,
        None,
        None,
        None,
    )
    .await
    .unwrap();
    wait_entry_status(t, &entry_uuid(&id), EntryStatus::Ready).await;
    id
}

/// A run reports its stages to the queue card: the saving stage arrives as soon
/// as the Opus encode starts, with no estimate yet, and the completing report
/// carries `done == total` and a zero estimate, so a long encode is
/// distinguishable from synthesis and has a visible finish line.
#[tokio::test(flavor = "multi_thread")]
async fn synthesis_reports_the_saving_stage_and_its_completion() {
    let t = build_test_app();

    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "текст для озвучки".to_string(),
        false,
        None,
        None,
        None,
        None,
    )
    .await
    .unwrap();
    wait_entry_status(&t, &entry_uuid(&id), EntryStatus::Ready).await;

    // Clone the payloads so no event-log guard survives into the await below.
    let saving: Vec<serde_json::Value> = {
        let log = t.engine_events.lock().unwrap();
        log.iter()
            .filter(|(name, payload)| {
                name == "synthesis_progress"
                    && payload["entry_id"] == id.as_str()
                    && payload["stage"] == "saving"
            })
            .map(|(_, payload)| payload.clone())
            .collect()
    };

    assert!(!saving.is_empty(), "the encode stage must be reported");
    assert!(
        saving[0]["eta_sec"].is_null(),
        "the first report of a stage has no measurement yet: {:?}",
        saving[0]
    );
    let last = saving.last().expect("at least one saving report");
    assert_eq!(
        last["done"], last["total"],
        "the final report completes the stage"
    );
    assert_eq!(last["eta_sec"], 0, "nothing remains at completion");

    // Nothing may arrive after the terminal status: the reaper closed the
    // run's sink, so a straggling encoder thread cannot revive the card.
    let reported = || {
        t.engine_events
            .lock()
            .unwrap()
            .iter()
            .filter(|(name, _)| name == "synthesis_progress")
            .count()
    };
    let after_ready = reported();
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    assert_eq!(
        reported(),
        after_ready,
        "progress after the terminal status"
    );
}

// ── generation timings ───────────────────────────────────────────────

/// The snapshot persisted with a finished recording carries the measured stage
/// costs, so the parameters dialog can show what the listener waited for. The
/// staged-WAV engine reports a separate save stage, so both numbers and the
/// total must be present and ordered.
#[tokio::test(flavor = "multi_thread")]
async fn generation_snapshot_records_measured_stage_timings() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;

    let entry = t
        .state()
        .storage
        .get_entry(&entry_uuid(&id))
        .expect("entry exists");
    let timings = entry
        .generation
        .and_then(|g| g.timings)
        .expect("a finished generation records its timings");

    assert!(
        timings.saving_ms.is_some(),
        "this engine reports a separate save stage, so the save cost exists"
    );
    let saving = timings.saving_ms.expect("checked above");
    assert_eq!(
        timings.total_ms,
        timings.synthesis_ms + saving,
        "the total is the two stages, nothing else"
    );
}

// ── delete_entry ─────────────────────────────────────────────────────

/// Deleting the currently-playing entry stops playback before removing
/// the entry and its files. (The `playback_stopped` event itself is
/// emitted by the real `Player::stop` — `FakePlayer` deliberately emits
/// no events, so the assertion is on the recorded `stop` control call.)
#[tokio::test(flavor = "multi_thread")]
async fn delete_entry_stops_playback_and_removes_entry_and_files() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);
    let (audio_file, ts_file) = audio_paths(&t, &uuid);
    assert!(audio_file.exists());
    assert!(ts_file.exists());

    play_entry(t.state(), id.clone()).await.unwrap();
    assert_eq!(t.player.current_entry_id().as_deref(), Some(id.as_str()));
    assert!(t.player.is_playing());

    delete_entry(t.state(), id.clone()).await.unwrap();

    // stop() was issued, after playback had started.
    let calls = t.player.calls();
    let play_idx = calls
        .iter()
        .position(|c| matches!(c, PlayerCall::Play))
        .unwrap();
    let stop_idx = calls
        .iter()
        .position(|c| matches!(c, PlayerCall::Stop))
        .expect("delete_entry must stop the playing entry");
    assert!(stop_idx > play_idx);
    assert!(!t.player.is_playing());

    assert!(t.state().storage.get_entry(&uuid).is_none());
    assert!(!audio_file.exists());
    assert!(!ts_file.exists());
}

/// Deleting an entry that is *not* the playing one leaves playback alone.
#[tokio::test(flavor = "multi_thread")]
async fn delete_entry_of_other_entry_keeps_playback_running() {
    let t = build_test_app();
    let playing = add_ready_entry(&t).await;
    let other = add_ready_entry(&t).await;

    play_entry(t.state(), playing.clone()).await.unwrap();
    delete_entry(t.state(), other.clone()).await.unwrap();

    assert!(
        t.player
            .calls()
            .iter()
            .all(|c| !matches!(c, PlayerCall::Stop))
    );
    assert!(t.player.is_playing());
    assert_eq!(
        t.player.current_entry_id().as_deref(),
        Some(playing.as_str())
    );
}

// ── regenerate_entry ─────────────────────────────────────────────────

/// Happy path: the entry is flagged `was_regenerated` (and emitted) and a
/// fresh synthesis replaces the stored audio in place — the file is rewritten
/// by the successful transcode, never deleted up front.
#[tokio::test(flavor = "multi_thread")]
async fn regenerate_entry_replaces_audio_and_resynthesizes() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);
    let (audio_file, _) = audio_paths(&t, &uuid);
    // Sentinel content: proves the new file was written from scratch,
    // not just left over from the first synthesis.
    std::fs::write(&audio_file, b"old-marker").unwrap();

    let events = record_events(&t.app, &["entry_updated"]);
    regenerate_entry(t.app.handle().clone(), t.state(), id.clone(), false)
        .await
        .unwrap();

    wait_entry_status(&t, &uuid, EntryStatus::Ready).await;

    // The successful transcode replaced the sentinel in place.
    assert_ne!(std::fs::read(&audio_file).unwrap(), b"old-marker".to_vec());

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert!(entry.was_regenerated);
    assert!(entry.error_message.is_none());

    // The command emitted entry_updated carrying was_regenerated: true.
    let log = events.lock().unwrap();
    assert!(
        log.iter()
            .any(|(_, p)| p["entry"]["id"] == id && p["entry"]["was_regenerated"] == true)
    );
}

/// A regeneration that fails must not cost the user the recording it was about
/// to replace: the file stays on disk, the entry returns to `ready` (the only
/// status playback accepts), and the failure still surfaces through
/// `error_message` and `tts_error`.
#[tokio::test(flavor = "multi_thread")]
async fn regenerate_entry_failure_keeps_previous_audio_and_restores_ready() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);
    let (audio_file, timestamps_file) = audio_paths(&t, &uuid);
    let audio_before = std::fs::read(&audio_file).unwrap();
    let timestamps_before = std::fs::read(&timestamps_file).unwrap();

    t.engine.fail_with("stub regeneration boom");
    let events = record_events(&t.app, &["entry_updated", "tts_error"]);

    regenerate_entry(t.app.handle().clone(), t.state(), id.clone(), false)
        .await
        .unwrap();
    // Wait on the event, not the status: the failure mutation lands before the
    // emits, and `tts_error` is emitted last.
    wait_until("tts_error emitted", TIMEOUT, || {
        events.lock().unwrap().iter().any(|(n, _)| n == "tts_error")
    })
    .await;

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.status, EntryStatus::Ready);
    assert!(entry.was_regenerated);
    assert_eq!(
        entry.audio_path.as_deref(),
        Some(format!("{uuid}.opus").as_str()),
        "the entry keeps pointing at the recording it owned"
    );
    assert!(
        entry
            .error_message
            .as_deref()
            .unwrap_or_default()
            .contains("stub regeneration boom")
    );

    assert_eq!(
        std::fs::read(&audio_file).unwrap(),
        audio_before,
        "the failed regeneration must not touch the stored audio"
    );
    assert_eq!(
        std::fs::read(&timestamps_file).unwrap(),
        timestamps_before,
        "the failed regeneration must not touch the timestamps"
    );

    {
        let log = events.lock().unwrap();
        let ready_idx = log
            .iter()
            .position(|(n, p)| {
                n == "entry_updated"
                    && p["entry"]["status"] == "ready"
                    && p["entry"]["error_message"]
                        .as_str()
                        .is_some_and(|message| message.contains("stub regeneration boom"))
            })
            .expect("entry_updated(ready + error_message) must be emitted");
        let tts_idx = log
            .iter()
            .position(|(n, _)| n == "tts_error")
            .expect("tts_error must be emitted");
        assert!(
            ready_idx < tts_idx,
            "entry_updated(ready) precedes tts_error"
        );
    }

    // The restored recording is playable again without another synthesis.
    play_entry(t.state(), id).await.unwrap();
    assert!(t.player.is_playing());
}

/// A WAV-backed entry (the codec fallback) is protected too: the engine writes
/// its output under the staging name, so neither the published `<id>.wav` nor a
/// run that never reaches publication can damage it.
#[tokio::test(flavor = "multi_thread")]
async fn regenerate_entry_failure_keeps_a_wav_backed_recording() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);
    let (opus_file, _) = audio_paths(&t, &uuid);
    let wav_name = format!("{uuid}.wav");
    let wav_file = audio_dir(&t).join(&wav_name);
    let audio_before = std::fs::read(&opus_file).unwrap();
    std::fs::write(&wav_file, &audio_before).unwrap();
    std::fs::remove_file(&opus_file).unwrap();
    let mut entry = t.state().storage.get_entry(&uuid).unwrap();
    entry.audio_path = Some(wav_name.clone());
    t.state().storage.update_entry(entry).unwrap();

    t.engine.fail_with("stub regeneration boom");
    let events = record_events(&t.app, &["tts_error"]);

    regenerate_entry(t.app.handle().clone(), t.state(), id.clone(), false)
        .await
        .unwrap();
    wait_until("tts_error emitted", TIMEOUT, || {
        events.lock().unwrap().iter().any(|(n, _)| n == "tts_error")
    })
    .await;

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.status, EntryStatus::Ready);
    assert_eq!(entry.audio_path.as_deref(), Some(wav_name.as_str()));
    assert_eq!(
        std::fs::read(&wav_file).unwrap(),
        audio_before,
        "the wav-backed recording must survive a failed regeneration"
    );
    assert!(
        !audio_dir(&t).join(staged_wav_filename(&uuid)).exists(),
        "the staged output of a failed run is removed"
    );
}

/// A failure that happens before the TTS stage still restores a playable entry
/// and reports it: nothing renders `error_message`, so without the event the
/// user would see the spinner disappear with no explanation.
#[tokio::test(flavor = "multi_thread")]
async fn regenerate_entry_normalization_failure_reports_and_keeps_audio() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);
    let (audio_file, _) = audio_paths(&t, &uuid);
    let audio_before = std::fs::read(&audio_file).unwrap();
    // Whitespace normalizes to an empty text, which aborts before `mark_processing`.
    let mut entry = t.state().storage.get_entry(&uuid).unwrap();
    entry.original_text = "   ".to_string();
    t.state().storage.update_entry(entry).unwrap();

    let events = record_events(&t.app, &["tts_error"]);
    regenerate_entry(t.app.handle().clone(), t.state(), id.clone(), false)
        .await
        .unwrap();
    wait_until("tts_error emitted", TIMEOUT, || {
        events.lock().unwrap().iter().any(|(n, _)| n == "tts_error")
    })
    .await;

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.status, EntryStatus::Ready);
    assert!(
        entry
            .error_message
            .as_deref()
            .unwrap_or_default()
            .contains("пустой текст")
    );
    assert_eq!(
        std::fs::read(&audio_file).unwrap(),
        audio_before,
        "the previous recording survives a normalization failure"
    );
    let log = events.lock().unwrap();
    assert!(
        log.iter().any(|(n, p)| {
            n == "tts_error"
                && p["message"]
                    .as_str()
                    .is_some_and(|m| m.contains("пустой текст"))
        }),
        "the failure must reach the user through tts_error"
    );
}

/// Cancelling a regeneration keeps the recording the run was going to replace
/// and returns the entry to `ready`: a `cancelled` entry would orphan the file
/// from playback, which is the state this change exists to prevent.
#[tokio::test(flavor = "multi_thread")]
async fn cancel_synthesis_during_regeneration_keeps_audio_and_returns_ready() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);
    let (audio_file, _) = audio_paths(&t, &uuid);
    let audio_before = std::fs::read(&audio_file).unwrap();

    t.engine.block_synthesis();
    regenerate_entry(t.app.handle().clone(), t.state(), id.clone(), false)
        .await
        .unwrap();
    wait_until("regeneration entered TTS stage", TIMEOUT, || {
        t.state().synthesize_entered.lock().contains(&uuid)
    })
    .await;

    cancel_synthesis(t.app.handle().clone(), t.state(), id.clone())
        .await
        .unwrap();

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.status, EntryStatus::Ready);
    assert!(entry.audio_path.is_some());
    assert_eq!(
        std::fs::read(&audio_file).unwrap(),
        audio_before,
        "cancelling a regeneration must not touch the stored audio"
    );
    assert!(t.state().synthesis_tasks.lock().is_empty());

    play_entry(t.state(), id).await.unwrap();
    assert!(t.player.is_playing());
}

/// A cancelled run stops reporting at once: the blocking encode thread survives
/// the task abort, so `cancel_synthesis` closes the run's sink instead of
/// relying on the task's own cleanup.
#[tokio::test(flavor = "multi_thread")]
async fn cancel_synthesis_closes_the_runs_progress_sink() {
    let t = build_test_app();
    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "длинный текст для отмены".to_string(),
        false,
        None,
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let uuid = entry_uuid(&id);
    t.engine.block_synthesis();
    wait_until("run registered its progress sink", TIMEOUT, || {
        t.state().progress_sinks.lock().contains_key(&uuid)
    })
    .await;
    let sink = t
        .state()
        .progress_sinks
        .lock()
        .get(&uuid)
        .cloned()
        .expect("sink registered before the run was cancelled");

    cancel_synthesis(t.app.handle().clone(), t.state(), id)
        .await
        .unwrap();

    assert!(
        sink.is_closed(),
        "cancel must close the run's sink, not just abort its task"
    );
}
/// The late-result cleanup keeps a file the entry still references: a cancelled
/// regeneration and its late result share the canonical per-entry name, so a
/// name-based delete would wipe the restored recording.
#[tokio::test(flavor = "multi_thread")]
async fn discard_late_files_keeps_files_the_entry_references() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);
    let (audio_file, timestamps_file) = audio_paths(&t, &uuid);
    let stray = format!("{uuid}.wav");
    std::fs::write(audio_dir(&t).join(&stray), b"partial").unwrap();
    let staged = staged_wav_filename(&uuid);
    std::fs::write(audio_dir(&t).join(&staged), b"partial").unwrap();
    let part = format!("{uuid}.{}", crate::audio::OPUS_PART_EXTENSION);
    std::fs::write(audio_dir(&t).join(&part), b"partial").unwrap();

    discard_late_files(
        &t.state().storage,
        &uuid,
        [
            format!("{uuid}.opus"),
            format!("{uuid}.timestamps.json"),
            stray.clone(),
            staged.clone(),
            part.clone(),
        ],
    );

    assert!(audio_file.exists(), "referenced audio must survive");
    assert!(
        timestamps_file.exists(),
        "referenced timestamps must survive"
    );
    assert!(
        !audio_dir(&t).join(&stray).exists(),
        "a file the entry does not reference is removed"
    );
    assert!(
        !audio_dir(&t).join(&staged).exists() && !audio_dir(&t).join(&part).exists(),
        "transient synthesis artifacts are removed"
    );
    assert_eq!(
        t.state().storage.get_entry(&uuid).unwrap().status,
        EntryStatus::Ready
    );
}

/// A `cancelled` entry is terminal until regenerated: `regenerate_entry`
/// accepts it and restarts synthesis from scratch (back to `ready`).
#[tokio::test(flavor = "multi_thread")]
async fn regenerate_entry_restarts_a_cancelled_entry() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);

    // Simulate an earlier cancellation.
    let entry = t.state().storage.get_entry(&uuid).unwrap();
    let mut cancelled = entry.clone();
    cancelled.status = EntryStatus::Cancelled;
    t.state().storage.update_entry(cancelled).unwrap();

    regenerate_entry(t.app.handle().clone(), t.state(), id.clone(), false)
        .await
        .unwrap();

    wait_entry_status(&t, &uuid, EntryStatus::Ready).await;
    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert!(entry.was_regenerated);
}

/// With `play_when_ready: true` the regenerated audio autoplays once the
/// fresh synthesis reaches `ready` — the same autoplay rule as the initial
/// synthesis.
#[tokio::test(flavor = "multi_thread")]
async fn regenerate_entry_with_play_when_ready_autoplays_fresh_audio() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);

    regenerate_entry(t.app.handle().clone(), t.state(), id.clone(), true)
        .await
        .unwrap();

    // The poller can observe `ready` in the window between the storage write
    // and the autoplay calls, so wait for the player calls themselves.
    wait_until("autoplay after regeneration", TIMEOUT, || {
        t.player.calls().len() == 2
    })
    .await;

    let (expected_path, _) = audio_paths(&t, &uuid);
    let calls = t.player.calls();
    assert_eq!(calls.len(), 2);
    match &calls[0] {
        PlayerCall::Load(path, entry_id) => {
            assert_eq!(path, &expected_path);
            assert_eq!(entry_id, &id);
        }
        other => panic!("expected Load first, got {other:?}"),
    }
    assert!(matches!(calls[1], PlayerCall::Play));
    assert!(t.player.is_playing());
}

/// Regeneration is rejected while the entry is `processing`; the
/// in-flight synthesis must continue undisturbed.
#[tokio::test(flavor = "multi_thread")]
async fn regenerate_entry_rejects_processing_entry_and_synthesis_continues() {
    let t = build_test_app();
    t.engine.block_synthesis();
    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "текст".to_string(),
        false,
        None,
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let uuid = entry_uuid(&id);
    wait_entry_status(&t, &uuid, EntryStatus::Processing).await;

    let err = regenerate_entry(t.app.handle().clone(), t.state(), id.clone(), false)
        .await
        .unwrap_err();
    match err {
        CommandError::SynthesisError { code, params, .. } => {
            assert_eq!(code, "synthesis.in_progress");
            assert_eq!(params, vec![id]);
        }
        other => panic!("expected SynthesisError, got {other:?}"),
    }

    // Releasing the gate lets the original synthesis finish normally.
    t.engine.release_synthesis();
    wait_entry_status(&t, &uuid, EntryStatus::Ready).await;
}

// ── cancel_synthesis (new #129 semantics) ─────────────────────────────

/// Cancelling an in-flight synthesis aborts the spawned task, flips the
/// entry to `cancelled` (emitting `entry_updated`), and clears both
/// registries. Nothing is resurrected afterwards: no `ready` event, no
/// autoplay — even though the entry was added with `play_when_ready`.
#[tokio::test(flavor = "multi_thread")]
async fn cancel_synthesis_aborts_in_flight_task_and_marks_entry_cancelled() {
    let t = build_test_app();
    t.engine.block_synthesis();
    let events = record_events(&t.app, &["entry_updated"]);
    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "текст".to_string(),
        true,
        None,
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let uuid = entry_uuid(&id);
    // Deterministic "inside the TTS stage": the marker is set right
    // before the (blocked) engine await.
    wait_until("entry entered TTS stage", TIMEOUT, || {
        t.state().synthesize_entered.lock().contains(&uuid)
    })
    .await;

    cancel_synthesis(t.app.handle().clone(), t.state(), id.clone())
        .await
        .unwrap();

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.status, EntryStatus::Cancelled);
    assert!(t.state().synthesis_tasks.lock().is_empty());
    assert!(t.state().synthesize_entered.lock().is_empty());

    // The flip to cancelled is emitted; the `ready`-must-not-follow check
    // comes after the gate is released below.
    {
        let payload =
            wait_entry_updated_matching(&events, |p| p["entry"]["status"] == "cancelled").await;
        assert_eq!(payload["entry"]["id"], id);
    }

    // The task was aborted at the blocked await: releasing the gate
    // changes nothing — no ready event and no autoplay.
    t.engine.release_synthesis();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let log = events.lock().unwrap();
    assert!(log.iter().all(|(_, p)| p["entry"]["status"] != "ready"));
    assert!(t.player.calls().is_empty());
}

/// Cancelling an idle (pending, no synthesis task) entry succeeds and flips
/// it to `cancelled` with an `entry_updated` event.
#[tokio::test(flavor = "multi_thread")]
async fn cancel_synthesis_on_idle_entry_succeeds_and_marks_cancelled() {
    let t = build_test_app();
    let entry = t.state().storage.add_entry("текст".to_string()).unwrap();
    let id = entry.id.to_string();

    let events = record_events(&t.app, &["entry_updated"]);
    cancel_synthesis(t.app.handle().clone(), t.state(), id.clone())
        .await
        .unwrap();

    let stored = t.state().storage.get_entry(&entry.id).unwrap();
    assert_eq!(stored.status, EntryStatus::Cancelled);
    let log = events.lock().unwrap();
    assert!(
        log.iter()
            .any(|(_, p)| p["entry"]["id"] == id && p["entry"]["status"] == "cancelled")
    );
}

// ── play_entry ───────────────────────────────────────────────────────

/// A non-ready (pending) entry is rejected with `playback_error` and the
/// player is never touched.
#[tokio::test(flavor = "multi_thread")]
async fn play_entry_rejects_non_ready_entry() {
    let t = build_test_app();
    let entry = t.state().storage.add_entry("текст".to_string()).unwrap();

    let err = play_entry(t.state(), entry.id.to_string())
        .await
        .unwrap_err();
    match err {
        CommandError::PlaybackError { code, .. } => assert_eq!(code, "entry.not_ready"),
        other => panic!("expected PlaybackError, got {other:?}"),
    }
    assert!(t.player.calls().is_empty());
}

/// A ready entry is loaded (full audio path + entry id) and played.
#[tokio::test(flavor = "multi_thread")]
async fn play_entry_loads_audio_and_starts_playback() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;

    play_entry(t.state(), id.clone()).await.unwrap();

    let (expected_path, _) = audio_paths(&t, &entry_uuid(&id));
    let calls = t.player.calls();
    assert_eq!(calls.len(), 2);
    match &calls[0] {
        PlayerCall::Load(path, entry_id) => {
            assert_eq!(path, &expected_path);
            assert_eq!(entry_id, &id);
        }
        other => panic!("expected Load first, got {other:?}"),
    }
    assert!(matches!(calls[1], PlayerCall::Play));
    assert_eq!(t.player.current_entry_id().as_deref(), Some(id.as_str()));
    assert!(t.player.is_playing());
}

// ── update_config rollback ───────────────────────────────────────────

/// A failed engine switch (deterministic `engine_unknown` for "nemo")
/// aborts `update_config` with `config_error`: the previous config stays
/// on disk and the active engine is untouched.
#[tokio::test(flavor = "multi_thread")]
async fn update_config_failed_engine_switch_preserves_previous_config() {
    let t = build_test_app();
    let before = get_config(t.state()).await.unwrap();
    assert_eq!(before.engine, "teratts");

    let patch = UIConfigPatch {
        engine: Some("nemo".to_string()),
        ..Default::default()
    };
    let err = update_config(t.app.handle().clone(), t.state(), patch)
        .await
        .unwrap_err();
    match err {
        CommandError::ConfigError { code, message, .. } => {
            // The inner ttsd/switcher site id passes through so the frontend
            // can explain the failure; the raw detail stays as fallback.
            assert_eq!(code, "engine_unknown");
            assert!(
                message.is_some(),
                "raw engine-switch detail must be preserved as the fallback"
            );
        }
        other => panic!("expected ConfigError, got {other:?}"),
    }

    let after = get_config(t.state()).await.unwrap();
    assert_eq!(
        serde_json::to_value(&after).unwrap(),
        serde_json::to_value(&before).unwrap(),
        "config must be unchanged after a failed engine switch"
    );
    assert_eq!(t.state().tts.kind(), EngineKind::TeraTts);
}

/// The media-keys toggle is applied from the patch itself: every `true`
/// retries registration after a startup failure, `false` stops it, and an
/// unrelated patch leaves registration untouched.
#[tokio::test(flavor = "multi_thread")]
async fn update_config_media_keys_patch_controls_registration() {
    let t = build_test_app();

    for (enabled, expected) in [(false, "stop"), (true, "start"), (true, "start")] {
        let patch = UIConfigPatch {
            media_keys_enabled: Some(enabled),
            ..Default::default()
        };
        update_config(t.app.handle().clone(), t.state(), patch)
            .await
            .expect("media-keys patch saves");
        let observed = t.state().media_controls.observations.lock().clone();
        assert_eq!(observed.last().copied(), Some(expected));
    }

    let before = t.state().media_controls.observations.lock().len();
    let patch = UIConfigPatch {
        theme: Some("dark".to_owned()),
        ..Default::default()
    };
    update_config(t.app.handle().clone(), t.state(), patch)
        .await
        .expect("unrelated patch saves");
    assert_eq!(t.state().media_controls.observations.lock().len(), before);
}

/// Picking `silero_native` without a downloaded bundle aborts
/// `update_config` with `config_error` (the switcher fails fast with
/// `engine_unavailable`): the previous config stays on disk and the active
/// engine is untouched — same rollback contract as an unknown engine.
#[tokio::test(flavor = "multi_thread")]
async fn update_config_silero_native_without_bundle_preserves_previous_config() {
    let t = build_test_app();
    let before = get_config(t.state()).await.unwrap();
    assert_eq!(before.engine, "teratts");

    let patch = UIConfigPatch {
        engine: Some("silero_native".to_string()),
        ..Default::default()
    };
    let err = update_config(t.app.handle().clone(), t.state(), patch)
        .await
        .unwrap_err();
    match err {
        CommandError::ConfigError { code, .. } => assert_eq!(code, "native.bundle_missing"),
        other => panic!("expected ConfigError, got {other:?}"),
    }

    let after = get_config(t.state()).await.unwrap();
    assert_eq!(
        serde_json::to_value(&after).unwrap(),
        serde_json::to_value(&before).unwrap(),
        "config must be unchanged after a failed engine switch"
    );
    assert_eq!(t.state().tts.kind(), EngineKind::TeraTts);
}

/// A settings patch must not re-apply the stored engine. With the saved engine
/// pinned to an un-downloadable bundle the old path failed the save — and could
/// undo a concurrent engine switch with the engine value it read before that
/// switch. The patch now persists and leaves the active engine alone.
#[tokio::test(flavor = "multi_thread")]
async fn update_config_does_not_reapply_the_stored_engine() {
    let t = build_test_app();
    let mut config = t.state().storage.load_config().unwrap();
    config.engine = "silero_native".to_string();
    t.state()
        .storage
        .save_config(&config)
        .expect("engine pinned to an unavailable bundle");

    let patch = UIConfigPatch {
        theme: Some("dark".to_string()),
        ..Default::default()
    };
    update_config(t.app.handle().clone(), t.state(), patch)
        .await
        .expect("a settings patch must not depend on the stored engine activating");

    let saved = t.state().storage.load_config().unwrap();
    assert_eq!(saved.theme, "dark");
    assert_eq!(
        saved.engine, "silero_native",
        "an unrelated patch keeps the stored engine"
    );
    assert_eq!(t.state().tts.kind(), EngineKind::TeraTts);
}

/// `get_available_engines` reports `silero_native` as unavailable with a
/// coded reason when no bundle is installed (the test app's bundle dir is
/// an empty TempDir).
#[tokio::test(flavor = "multi_thread")]
async fn get_available_engines_reports_silero_native_unavailable_without_bundle() {
    let t = build_test_app();
    let engines = get_available_engines(t.state()).await.unwrap();
    assert!(!engines.silero_native.available);
    let reason = engines.silero_native.reason.expect("reason set");
    assert_eq!(reason.code, "native.bundle_missing");
}

// ── events ───────────────────────────────────────────────────────────

/// `delete_audio` drops the audio/timestamps files, resets the entry to
/// `pending`, and emits `entry_updated` with the reset entry.
#[tokio::test(flavor = "multi_thread")]
async fn delete_audio_resets_entry_and_emits_entry_updated() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);
    let (audio_file, ts_file) = audio_paths(&t, &uuid);

    let events = record_events(&t.app, &["entry_updated"]);
    delete_audio(t.app.handle().clone(), t.state(), id.clone())
        .await
        .unwrap();

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.status, EntryStatus::Pending);
    assert!(entry.audio_path.is_none());
    assert!(entry.timestamps_path.is_none());
    assert!(entry.duration_sec.is_none());
    assert!(!audio_file.exists());
    assert!(!ts_file.exists());

    let payload = wait_entry_updated_matching(&events, |p| {
        p["entry"]["status"] == "pending" && p["entry"]["audio_path"].is_null()
    })
    .await;
    assert_eq!(payload["entry"]["id"], id);
}

// ── set_entry_display_mode ───────────────────────────────────────────

/// Switching the display mode persists it and emits `entry_updated`, leaving
/// the immutable source format and the synthesized artifacts (normalized
/// text, audio, timestamps) untouched.
#[tokio::test(flavor = "multi_thread")]
async fn set_entry_display_mode_persists_and_preserves_audio_artifacts() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);
    let before = t.state().storage.get_entry(&uuid).unwrap();

    let events = record_events(&t.app, &["entry_updated"]);
    set_entry_display_mode(
        t.app.handle().clone(),
        t.state(),
        id.clone(),
        DisplayMode::Plain,
    )
    .await
    .unwrap();

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.display_mode, Some(DisplayMode::Plain));
    assert_eq!(
        entry.format, before.format,
        "the source format is immutable"
    );
    assert_eq!(entry.normalized_text, before.normalized_text);
    assert_eq!(entry.audio_path, before.audio_path);
    assert_eq!(entry.timestamps_path, before.timestamps_path);
    assert_eq!(entry.status, EntryStatus::Ready);

    let payload =
        wait_entry_updated_matching(&events, |p| p["entry"]["display_mode"] == "plain").await;
    assert_eq!(payload["entry"]["id"], id);
}

/// The source format is written once at ingestion: switching the viewer's
/// display mode never rewrites it.
#[tokio::test(flavor = "multi_thread")]
async fn set_entry_display_mode_leaves_source_format_unchanged() {
    let t = build_test_app();
    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "# Заголовок".to_string(),
        false,
        Some(TextFormat::Markdown),
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let uuid = entry_uuid(&id);
    wait_entry_status(&t, &uuid, EntryStatus::Ready).await;

    set_entry_display_mode(
        t.app.handle().clone(),
        t.state(),
        id.clone(),
        DisplayMode::Plain,
    )
    .await
    .unwrap();

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.display_mode, Some(DisplayMode::Plain));
    assert_eq!(entry.format, Some(TextFormat::Markdown));
}

/// A well-formed but unknown id is a typed `not_found` error and emits
/// nothing.
#[tokio::test(flavor = "multi_thread")]
async fn set_entry_display_mode_unknown_entry_is_rejected() {
    let t = build_test_app();
    let events = record_events(&t.app, &["entry_updated"]);

    let err = set_entry_display_mode(
        t.app.handle().clone(),
        t.state(),
        uuid::Uuid::new_v4().to_string(),
        DisplayMode::Rendered,
    )
    .await
    .unwrap_err();

    assert!(matches!(err, CommandError::NotFound { .. }));
    assert!(events.lock().unwrap().is_empty());
}

// ── set_entry_title / set_entry_note ────────────────────────

/// A newly added entry carries a title seeded from its first line; the
/// editable command trims the new value, persists it and emits it.
#[tokio::test(flavor = "multi_thread")]
async fn set_entry_title_trims_persists_and_emits() {
    let t = build_test_app();
    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "# Заголовок\n\nТекст".to_string(),
        false,
        Some(TextFormat::Markdown),
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let uuid = entry_uuid(&id);
    wait_entry_status(&t, &uuid, EntryStatus::Ready).await;
    assert_eq!(
        t.state().storage.get_entry(&uuid).unwrap().title.as_deref(),
        Some("Заголовок"),
        "the title is seeded from the first line on add"
    );

    let events = record_events(&t.app, &["entry_updated"]);
    set_entry_title(
        t.app.handle().clone(),
        t.state(),
        id.clone(),
        Some("  Новое имя  ".to_string()),
    )
    .await
    .unwrap();

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.title.as_deref(), Some("Новое имя"));
    // A display-only edit never touches the recording.
    assert_eq!(entry.status, EntryStatus::Ready);
    assert!(entry.audio_path.is_some());

    let payload =
        wait_entry_updated_matching(&events, |p| p["entry"]["title"] == "Новое имя").await;
    assert_eq!(payload["entry"]["id"], id);
}

/// Empty and whitespace-only titles clear the stored value, so the UI falls
/// back to the derived title instead of rendering an empty header.
#[tokio::test(flavor = "multi_thread")]
async fn set_entry_title_empty_clears_to_none() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);

    set_entry_title(
        t.app.handle().clone(),
        t.state(),
        id.clone(),
        Some("  ".into()),
    )
    .await
    .unwrap();
    assert_eq!(t.state().storage.get_entry(&uuid).unwrap().title, None);

    set_entry_title(
        t.app.handle().clone(),
        t.state(),
        id.clone(),
        Some("Имя".into()),
    )
    .await
    .unwrap();
    set_entry_title(t.app.handle().clone(), t.state(), id.clone(), None)
        .await
        .unwrap();
    assert_eq!(t.state().storage.get_entry(&uuid).unwrap().title, None);
}

/// The title limit is enforced in Unicode characters, not bytes.
#[tokio::test(flavor = "multi_thread")]
async fn set_entry_title_caps_at_200_chars() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);

    let long = "ж".repeat(250);
    set_entry_title(t.app.handle().clone(), t.state(), id.clone(), Some(long))
        .await
        .unwrap();
    let title = t.state().storage.get_entry(&uuid).unwrap().title.unwrap();
    assert_eq!(title.chars().count(), 200);
}

/// The cap runs before the final trim: a 200th character that is a space must
/// not survive as a trailing space in the stored title.
#[tokio::test(flavor = "multi_thread")]
async fn set_entry_title_caps_then_trims_trailing_space() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);

    let long = format!("{} хвост", "ж".repeat(199));
    set_entry_title(t.app.handle().clone(), t.state(), id.clone(), Some(long))
        .await
        .unwrap();
    let title = t.state().storage.get_entry(&uuid).unwrap().title.unwrap();
    assert_eq!(title.chars().count(), 199);
    assert!(!title.ends_with(' '));
}

/// Notes persist with their internal newlines, are trimmed at the edges,
/// capped at 2000 characters, and clear to `None` when empty.
#[tokio::test(flavor = "multi_thread")]
async fn set_entry_note_trims_and_caps() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);

    set_entry_note(
        t.app.handle().clone(),
        t.state(),
        id.clone(),
        Some("  первая строка\nвторая строка  ".into()),
    )
    .await
    .unwrap();
    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.note.as_deref(), Some("первая строка\nвторая строка"));
    // The note is metadata: it never feeds the synthesis pipeline.
    let normalized_before = entry.normalized_text.clone();
    assert_eq!(entry.status, EntryStatus::Ready);

    let long = "я".repeat(2100);
    set_entry_note(t.app.handle().clone(), t.state(), id.clone(), Some(long))
        .await
        .unwrap();
    let note = t.state().storage.get_entry(&uuid).unwrap().note.unwrap();
    assert_eq!(note.chars().count(), 2000);
    assert_eq!(
        t.state().storage.get_entry(&uuid).unwrap().normalized_text,
        normalized_before,
        "editing the note must not re-run or alter normalization"
    );

    set_entry_note(
        t.app.handle().clone(),
        t.state(),
        id.clone(),
        Some("   ".into()),
    )
    .await
    .unwrap();
    assert_eq!(t.state().storage.get_entry(&uuid).unwrap().note, None);
}

/// Unknown ids are typed `not_found` errors and emit no event.
#[tokio::test(flavor = "multi_thread")]
async fn set_entry_title_and_note_unknown_entry_is_rejected() {
    let t = build_test_app();
    let events = record_events(&t.app, &["entry_updated"]);
    let missing = uuid::Uuid::new_v4().to_string();

    let err = set_entry_title(
        t.app.handle().clone(),
        t.state(),
        missing.clone(),
        Some("x".into()),
    )
    .await
    .unwrap_err();
    assert!(matches!(err, CommandError::NotFound { .. }));

    let err = set_entry_note(t.app.handle().clone(), t.state(), missing, Some("x".into()))
        .await
        .unwrap_err();
    assert!(matches!(err, CommandError::NotFound { .. }));
    assert!(events.lock().unwrap().is_empty());
}

/// Marking an entry important is a display-only flag: it persists, emits
/// `entry_updated`, and never touches the recording fields or the status, so
/// it works for an entry that is still synthesizing as well.
#[tokio::test(flavor = "multi_thread")]
async fn set_entry_important_persists_and_emits() {
    let t = build_test_app();
    let id = add_ready_entry(&t).await;
    let uuid = entry_uuid(&id);
    let before = t.state().storage.get_entry(&uuid).unwrap();

    let events = record_events(&t.app, &["entry_updated"]);
    set_entry_important(t.app.handle().clone(), t.state(), id.clone(), true)
        .await
        .unwrap();

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert!(entry.important);
    assert_eq!(entry.status, EntryStatus::Ready);
    assert_eq!(entry.audio_path, before.audio_path);
    assert_eq!(entry.normalized_text, before.normalized_text);

    let payload = wait_entry_updated_matching(&events, |p| p["entry"]["important"] == true).await;
    assert_eq!(payload["entry"]["id"], id);

    set_entry_important(t.app.handle().clone(), t.state(), id.clone(), false)
        .await
        .unwrap();
    assert!(!t.state().storage.get_entry(&uuid).unwrap().important);
}

/// The flag can be set on an entry that is still synthesizing, and a later
/// regeneration keeps it: important is user metadata, not part of the
/// synthesis run.
#[tokio::test(flavor = "multi_thread")]
async fn set_entry_important_works_for_processing_and_survives_regeneration() {
    let t = build_test_app();
    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "текст для перегенерации".to_string(),
        false,
        None,
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let uuid = entry_uuid(&id);

    set_entry_important(t.app.handle().clone(), t.state(), id.clone(), true)
        .await
        .unwrap();
    assert!(t.state().storage.get_entry(&uuid).unwrap().important);

    wait_entry_status(&t, &uuid, EntryStatus::Ready).await;
    assert!(
        t.state().storage.get_entry(&uuid).unwrap().important,
        "the flag survives the synthesis that was in flight"
    );

    regenerate_entry(t.app.handle().clone(), t.state(), id.clone(), false)
        .await
        .unwrap();
    wait_entry_status(&t, &uuid, EntryStatus::Ready).await;
    assert!(
        t.state().storage.get_entry(&uuid).unwrap().important,
        "the flag survives regeneration"
    );
}

/// Unknown ids are typed `not_found` errors and emit no event.
#[tokio::test(flavor = "multi_thread")]
async fn set_entry_important_unknown_entry_is_rejected() {
    let t = build_test_app();
    let events = record_events(&t.app, &["entry_updated"]);
    let missing = uuid::Uuid::new_v4().to_string();

    let err = set_entry_important(t.app.handle().clone(), t.state(), missing, true)
        .await
        .unwrap_err();
    assert!(matches!(err, CommandError::NotFound { .. }));
    assert!(events.lock().unwrap().is_empty());
}

// ── HTML ingestion ─────────────────────────────────────────

/// `add_text_entry` with `format: "html"` persists the sanitized
/// `html_source` and synthesizes the extracted text, not the markup.
#[tokio::test(flavor = "multi_thread")]
async fn add_text_entry_with_html_params_persists_source_and_synthesizes_text() {
    let t = build_test_app();

    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "Вызови API".to_string(),
        false,
        Some(TextFormat::Html),
        Some("<p>Вызови <code>API</code></p>".to_string()),
        Some(crate::storage::schema::EntrySource::File),
        None,
    )
    .await
    .unwrap();
    let uuid = entry_uuid(&id);
    wait_entry_status(&t, &uuid, EntryStatus::Ready).await;

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.format, Some(TextFormat::Html));
    assert_eq!(
        entry.html_source.as_deref(),
        Some("<p>Вызови <code>API</code></p>")
    );
    assert_eq!(
        entry.source,
        Some(crate::storage::schema::EntrySource::File),
        "ingestion source annotation is persisted"
    );
    assert_eq!(entry.original_text, "Вызови API");
    // The pipeline normalized the extracted text under the active profile,
    // so the markup never reached synthesis.
    let normalized = entry.normalized_text.unwrap_or_default();
    assert!(normalized.contains("API"), "normalized: {normalized}");
    assert!(!normalized.contains('<'), "normalized: {normalized}");
}

/// A TTS-stage failure flips the entry to `error` and emits
/// `entry_updated` (status `error`) *before* `tts_error` — the ordering
/// the spec's "Synthesis Failure Event" requirement pins.
#[tokio::test(flavor = "multi_thread")]
async fn tts_failure_emits_entry_updated_error_then_tts_error() {
    let t = build_test_app();
    t.engine.fail_with("stub synthesis boom");
    let events = record_events(&t.app, &["entry_updated", "tts_error"]);

    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "текст".to_string(),
        false,
        None,
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let uuid = entry_uuid(&id);
    // Wait on the event, not the storage status: the status flips to
    // `error` *before* the events are emitted, so polling the status
    // would race the emits. `tts_error` is emitted last, so once it is
    // in the log every preceding event is too.
    wait_until("tts_error emitted", TIMEOUT, || {
        events.lock().unwrap().iter().any(|(n, _)| n == "tts_error")
    })
    .await;

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.status, EntryStatus::Error);
    assert!(
        entry
            .error_message
            .as_deref()
            .unwrap_or_default()
            .contains("stub synthesis boom")
    );

    let log = events.lock().unwrap();
    let err_idx = log
        .iter()
        .position(|(n, p)| n == "entry_updated" && p["entry"]["status"] == "error")
        .expect("entry_updated with status error must be emitted");
    let tts_idx = log
        .iter()
        .position(|(n, _)| n == "tts_error")
        .expect("tts_error must be emitted");
    assert!(err_idx < tts_idx, "entry_updated(error) precedes tts_error");
    assert_eq!(log[tts_idx].1["entry_id"], id);
    assert!(
        log[tts_idx].1["message"]
            .as_str()
            .unwrap()
            .contains("stub synthesis boom")
    );
}

/// `seek_to` forwards the absolute position to the player. (The
/// immediate `playback_position` emit lives in the real `Player::seek`,
/// which needs mpv; `FakePlayer` emits no events by design. The emitter
/// loop's own output is covered by
/// `test_support::tests::position_emitter_ticks_then_finishes_at_eof`.)
#[tokio::test(flavor = "multi_thread")]
async fn seek_to_forwards_absolute_seek_to_player() {
    let t = build_test_app();
    seek_to(t.state(), 2.0).await.unwrap();
    assert!(
        t.player
            .calls()
            .iter()
            .any(|c| matches!(c, PlayerCall::Seek(p) if (*p - 2.0).abs() < f64::EPSILON))
    );
}

// ── preview_normalize (restored from the plan journal: removed as a
//    tautological helper test in #124, reinstated at command level) ────

/// The preview runs the real pipeline through the real command with a
/// managed `AppState` and leaves no trace: no history entry, no audio
/// files, no spawned synthesis task.
#[tokio::test(flavor = "multi_thread")]
async fn preview_normalize_returns_text_without_history_or_audio_side_effects() {
    let t = build_test_app();

    let result = preview_normalize(t.state(), "Вызови getUserData() через API".to_string())
        .await
        .unwrap();
    assert!(!result.normalized.is_empty());

    assert!(get_entries(t.state()).await.unwrap().is_empty());
    assert_eq!(std::fs::read_dir(audio_dir(&t)).unwrap().count(), 0);
    assert!(t.state().synthesis_tasks.lock().is_empty());
}

// ── long input acceptance (no length limit; engines bound their own inference) ──

/// Long text is accepted with the Silero Native engine active: synthesis
/// runs in bounded chunks, so there is no length-based rejection.
/// Long input is normalized by `preview_normalize` with Silero Native active — in
/// full, with no content dropped.
/// Text of exactly 100 000 codepoints is accepted and synthesized.
#[tokio::test(flavor = "multi_thread")]
async fn add_text_entry_accepts_input_at_limit() {
    let t = build_test_app();

    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "а".repeat(100_000),
        false,
        None,
        None,
        None,
        None,
    )
    .await
    .expect("input at the limit must be accepted");
    wait_entry_status(&t, &entry_uuid(&id), EntryStatus::Ready).await;
}

/// With Silero active long input is ingested and synthesized (Silero has
/// always synthesized in bounded chunks).
#[tokio::test(flavor = "multi_thread")]
async fn add_text_entry_accepts_long_input_with_silero() {
    let t = build_test_app_with_kind(EngineKind::Silero);
    assert_eq!(t.state().tts.kind(), EngineKind::Silero);

    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "а".repeat(100_001),
        false,
        None,
        None,
        None,
        None,
    )
    .await
    .expect("long input must be accepted when Silero is active");
    wait_entry_status(&t, &entry_uuid(&id), EntryStatus::Ready).await;
}

/// With Silero active `preview_normalize` normalizes long input in full.
#[tokio::test(flavor = "multi_thread")]
async fn preview_normalize_accepts_long_input_with_silero() {
    let t = build_test_app_with_kind(EngineKind::Silero);

    let result = preview_normalize(t.state(), "а".repeat(100_001))
        .await
        .expect("long input must be normalized when Silero is active");
    assert_eq!(result.normalized.chars().count(), 100_001);
}

// ── set_speed / set_volume range guards ──────────────────────────────

/// The real `set_speed` command accepts the documented inclusive range
/// [0.5, 3.0], forwards each value to the player, and persists the last
/// one to `speech_rate`.
#[tokio::test(flavor = "multi_thread")]
async fn set_speed_accepts_inclusive_bounds_and_persists() {
    let t = build_test_app();

    for speed in [0.5_f32, 1.0, 2.0, 3.0] {
        set_speed(t.state(), speed).await.unwrap();
    }

    let speeds: Vec<f32> = t
        .player
        .calls()
        .iter()
        .filter_map(|c| match c {
            PlayerCall::SetSpeed(s) => Some(*s),
            _ => None,
        })
        .collect();
    assert_eq!(speeds, vec![0.5, 1.0, 2.0, 3.0]);
    assert_eq!(t.state().storage.load_config().unwrap().speech_rate, 3.0);
}

/// Speeds outside [0.5, 3.0] are rejected with `config_error` (not
/// clamped) and never reach the player.
#[tokio::test(flavor = "multi_thread")]
async fn set_speed_rejects_out_of_range() {
    let t = build_test_app();

    for speed in [0.499_999_f32, 3.000_001, -1.0] {
        let err = set_speed(t.state(), speed).await.unwrap_err();
        assert!(
            matches!(err, CommandError::ConfigError { .. }),
            "speed {speed} must be rejected with config_error, got {err:?}"
        );
    }
    assert!(
        t.player
            .calls()
            .iter()
            .all(|c| !matches!(c, PlayerCall::SetSpeed(_)))
    );
}

/// The real `set_volume` command accepts the documented inclusive range
/// [0.0, 1.0] and forwards each value to the player.
#[tokio::test(flavor = "multi_thread")]
async fn set_volume_accepts_inclusive_bounds() {
    let t = build_test_app();

    for volume in [0.0_f32, 0.5, 1.0] {
        set_volume(t.state(), volume).await.unwrap();
    }

    let volumes: Vec<f32> = t
        .player
        .calls()
        .iter()
        .filter_map(|c| match c {
            PlayerCall::SetVolume(v) => Some(*v),
            _ => None,
        })
        .collect();
    assert_eq!(volumes, vec![0.0, 0.5, 1.0]);
}

/// Volumes outside [0.0, 1.0] are rejected with `config_error` (not
/// clamped) and never reach the player.
#[tokio::test(flavor = "multi_thread")]
async fn set_volume_rejects_out_of_range() {
    let t = build_test_app();

    for volume in [-0.000_001_f32, 1.000_001, -1.0] {
        let err = set_volume(t.state(), volume).await.unwrap_err();
        assert!(
            matches!(err, CommandError::ConfigError { .. }),
            "volume {volume} must be rejected with config_error, got {err:?}"
        );
    }
    assert!(
        t.player
            .calls()
            .iter()
            .all(|c| !matches!(c, PlayerCall::SetVolume(_)))
    );
}

// ── generation-params snapshot (#243) ────────────────────────────────

/// A completed synthesis records a snapshot of the parameters that produced
/// the audio. The stub engine writes a well-formed 24 kHz WAV, so the whole
/// happy path is pinned: the rate comes from the rendered WAV header (read
/// before the transcode removes it), the stored file is Ogg Opus, and its
/// size is the final file's.
#[tokio::test(flavor = "multi_thread")]
async fn synthesis_records_generation_snapshot() {
    let t = build_test_app();

    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "Вызови getUserData()".to_string(),
        false,
        None,
        None,
        None,
        None,
    )
    .await
    .expect("entry accepted");
    let uuid = entry_uuid(&id);
    wait_entry_status(&t, &uuid, EntryStatus::Ready).await;

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.generation_count, 1);
    let g = entry.generation.expect("snapshot recorded on success");
    assert_eq!(g.engine, "teratts");
    assert_eq!(
        g.voice,
        t.state().storage.load_config().unwrap().teratts_voice,
        "voice is the resolved teratts_voice"
    );
    assert_eq!(g.model, None, "stub engine exposes no model identity");
    assert_eq!(
        g.sample_rate,
        Some(24_000),
        "rate read from the rendered WAV"
    );
    assert_eq!(g.audio_codec.as_deref(), Some("Ogg Opus"));
    assert!(g.audio_bytes.is_some(), "size of the final audio file");
    assert!(g.normalized_text_sha256.is_some());
    assert!(!g.app_version.is_empty());
    assert_eq!(g.code_block_mode.as_deref(), Some("brief"));
}

/// Switching the code block narration mode through `update_config` reaches
/// the shared pipeline live: the next synthesis normalizes fenced blocks in
/// the new mode, and its snapshot records the mode actually applied.
#[tokio::test(flavor = "multi_thread")]
async fn update_config_code_block_mode_applies_live_to_synthesis() {
    let t = build_test_app();

    // `update_config` routes through the engine switcher, which cannot
    // activate the (absent) silero-native bundle in tests: pin the saved
    // engine to the stub-active TeraTTS first (with the switcher's stub voice,
    // so `apply_config` is a no-op and the stub engine stays in place).
    let mut config = t.state().storage.load_config().unwrap();
    config.engine = "teratts".to_string();
    t.state()
        .storage
        .save_config(&config)
        .expect("engine pinned");

    let patch = UIConfigPatch {
        code_block_mode: Some("read".to_string()),
        ..Default::default()
    };
    update_config(t.app.handle().clone(), t.state(), patch)
        .await
        .expect("mode patch applied");

    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "```python\nprint('hi')\n```".to_string(),
        false,
        None,
        None,
        None,
        None,
    )
    .await
    .expect("entry accepted");
    let uuid = entry_uuid(&id);
    wait_entry_status(&t, &uuid, EntryStatus::Ready).await;

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(
        entry.normalized_text.as_deref(),
        Some("print('hi')"),
        "fenced block read by the engine after the live mode switch"
    );
    let g = entry.generation.expect("snapshot recorded");
    assert_eq!(g.code_block_mode.as_deref(), Some("read"));
}

/// Switching the English reading setting through `update_config` reaches the
/// shared pipeline live, and an unknown value canonicalizes to `auto` instead
/// of being persisted. Synthesis itself cannot tell the modes apart on the
/// stub TeraTTS (it narrates Latin prose either way), so the assertion is on the
/// shared state the next synthesis reads — the same state the code-block test
/// exercises end to end.
#[tokio::test(flavor = "multi_thread")]
async fn update_config_english_reading_reaches_the_shared_pipeline() {
    let t = build_test_app();

    // Pin the saved engine to the stub-active TeraTTS, as the code-block test
    // does: `update_config` routes through the switcher, which cannot activate
    // the absent silero-native bundle in tests.
    let mut config = t.state().storage.load_config().unwrap();
    config.engine = "teratts".to_string();
    t.state()
        .storage
        .save_config(&config)
        .expect("engine pinned");

    let patch = UIConfigPatch {
        english_reading: Some("narrated".to_string()),
        ..Default::default()
    };
    update_config(t.app.handle().clone(), t.state(), patch)
        .await
        .expect("reading patch applied");

    assert_eq!(
        t.state().pipeline.lock().english_reading(),
        crate::pipeline::EnglishReading::Narrated,
        "the shared pipeline serves the next synthesis"
    );
    assert_eq!(
        t.state().storage.load_config().unwrap().english_reading,
        "narrated"
    );

    // An unknown value is canonicalized on the way in, so the pipeline never
    // sees it.
    let patch = UIConfigPatch {
        english_reading: Some("bilingual".to_string()),
        ..Default::default()
    };
    update_config(t.app.handle().clone(), t.state(), patch)
        .await
        .expect("unknown value canonicalizes");
    assert_eq!(
        t.state().pipeline.lock().english_reading(),
        crate::pipeline::EnglishReading::Auto
    );
    assert_eq!(
        t.state().storage.load_config().unwrap().english_reading,
        "auto"
    );
}

/// Regeneration re-runs the same spawn path: the snapshot is overwritten
/// with the new voice and the count grows to 2.
#[tokio::test(flavor = "multi_thread")]
async fn regeneration_refreshes_generation_snapshot() {
    let t = build_test_app();

    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "Привет".to_string(),
        false,
        None,
        None,
        None,
        None,
    )
    .await
    .expect("entry accepted");
    let uuid = entry_uuid(&id);
    wait_entry_status(&t, &uuid, EntryStatus::Ready).await;

    // Persist the voice switch directly: `update_config` routes through the
    // engine switcher, which validates the (absent) silero-native bundle.
    let mut config = t.state().storage.load_config().unwrap();
    config.teratts_voice = "ru_f1".to_string();
    t.state()
        .storage
        .save_config(&config)
        .expect("voice switch persisted");

    regenerate_entry(t.app.handle().clone(), t.state(), id, false)
        .await
        .expect("regeneration accepted");
    wait_entry_status(&t, &uuid, EntryStatus::Ready).await;

    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.generation_count, 2);
    let g = entry.generation.expect("snapshot refreshed");
    assert_eq!(g.voice, "ru_f1");
}

/// HTML ingestion keeps image URLs in `html_source`, not in the extracted
/// TTS text. Asset preparation must scan the markup so relative images work.
#[tokio::test(flavor = "multi_thread")]
async fn html_file_import_prepares_assets_from_the_markup() {
    let t = build_test_app();
    let dir = t.state().storage.data_dir().join("import_source");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("a.png"),
        include_bytes!("../../tests/fixtures/images/2x2.png"),
    )
    .unwrap();
    let source = dir.join("report.html").to_string_lossy().into_owned();
    std::fs::write(&source, "<p>Текст</p>").unwrap();

    let id = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "Текст".to_string(),
        false,
        Some(TextFormat::Html),
        Some("<p>Текст</p><img src=\"a.png\">".to_string()),
        Some(EntrySource::File),
        Some(source),
    )
    .await
    .unwrap();
    let uuid = entry_uuid(&id);
    let entry = t.state().storage.get_entry(&uuid).unwrap();
    assert_eq!(entry.asset_mode, Some(ImportAssetMode::Hardlink));
    let manifest = std::fs::read_to_string(
        t.state()
            .storage
            .data_dir()
            .join("sources")
            .join(entry.asset_dir.unwrap())
            .join("manifest.json"),
    )
    .unwrap();
    assert!(manifest.contains("a.png"));
}

/// A failed asset preparation must not leave an asset-less entry in history.
#[tokio::test(flavor = "multi_thread")]
async fn failed_asset_preparation_leaves_no_entry() {
    let t = build_test_app();
    let result = add_text_entry(
        t.app.handle().clone(),
        t.state(),
        "Текст".to_string(),
        false,
        None,
        None,
        Some(EntrySource::File),
        Some("/no/such/report.md".to_string()),
    )
    .await;
    assert!(result.is_err());
    assert!(t.state().storage.get_all_entries().is_empty());
}

/// A legacy `engine: "piper"` must not block unrelated Settings saves: the
/// frontend deliberately omits `engine` from the patch, and the backend must
/// skip the engine switch without rejecting the whole patch.
#[tokio::test(flavor = "multi_thread")]
async fn update_config_keeps_legacy_piper_config_when_saving_other_fields() {
    let t = build_test_app();
    let mut config = t.state().storage.load_config().unwrap();
    config.engine = "piper".to_string();
    t.state().storage.save_config(&config).unwrap();

    update_config(
        t.app.handle().clone(),
        t.state(),
        UIConfigPatch {
            theme: Some("light".to_string()),
            ..Default::default()
        },
    )
    .await
    .expect("legacy engine must not block other settings");

    let saved = t.state().storage.load_config().unwrap();
    assert_eq!(saved.engine, "piper");
    assert_eq!(saved.theme, "light");
}
