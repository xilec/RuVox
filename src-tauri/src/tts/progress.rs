//! Progress of one synthesis run: the stage currently running and a
//! remaining-time estimate, delivered to the frontend as `synthesis_progress`
//! events (spec `ipc-commands`).
//!
//! The engine reports synthesized chunks, the command reports encoded frames;
//! both feed the same [`ProgressSink`]. It owns the one-second throttle, the
//! stage transition and the estimate, so a run emits at most about one event
//! per second no matter how often the producer calls in, and a stage change or
//! the final update is never lost to the throttle.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::Serialize;

use crate::storage::schema::EntryId;
use crate::tts::supervisor::Emitter;

/// Minimum spacing between two events of one run. Stage changes and the final
/// update bypass it.
const MIN_EMIT_INTERVAL: Duration = Duration::from_secs(1);

/// Measured steps kept for the smoothed rate.
const ETA_WINDOW: usize = 8;

/// Which half of a run is reporting. The wire names (`synthesizing` / `saving`)
/// are the `stage` values pinned by spec `ipc-commands`; the frontend mirrors
/// them in `SynthesisProgressPayload` (`src/lib/tauri.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SynthesisStage {
    /// The engine is producing audio.
    Synthesizing,
    /// The command is encoding the staged WAV to Opus.
    Saving,
}

/// `synthesis_progress` payload: which stage runs, how far it got in that
/// stage's units, and the backend's remaining-time estimate.
#[derive(Debug, Clone, Serialize)]
pub struct SynthesisProgressPayload {
    pub entry_id: EntryId,
    pub stage: SynthesisStage,
    pub done: u64,
    pub total: u64,
    /// `None` until the stage has a measurement — the card then shows the
    /// stage name alone.
    pub eta_sec: Option<u64>,
}

/// Smoothed remaining-time estimate from `(done, elapsed)` observations.
///
/// The rate is measured over the last [`ETA_WINDOW`] observations instead of
/// the whole run, so a stage whose units change size (chunks of different
/// audio length, a resampling encoder) converges instead of carrying its
/// initial rate forever. Unit-agnostic: synthesis counts chunks, saving counts
/// encoded frames.
#[derive(Debug, Default)]
pub struct EtaEstimator {
    samples: VecDeque<(u64, Duration)>,
}

impl EtaEstimator {
    /// Forget every measurement — a new stage has a new rate.
    pub fn reset(&mut self) {
        self.samples.clear();
    }

    /// Record progress and return the remaining seconds. `None` until at least
    /// one unit has been measured: the caller renders the stage without a
    /// number until then.
    pub fn observe(&mut self, done: u64, total: u64, elapsed: Duration) -> Option<u64> {
        if done == 0 || total == 0 {
            return None;
        }
        if done >= total {
            return Some(0);
        }

        self.samples.push_back((done, elapsed));
        while self.samples.len() > ETA_WINDOW {
            self.samples.pop_front();
        }
        let (first_done, first_elapsed) = *self.samples.front()?;
        let (last_done, last_elapsed) = *self.samples.back()?;
        let units = last_done.saturating_sub(first_done);
        let per_unit = if units == 0 {
            // A single observation, or several with no progress between them:
            // fall back to the average since the stage's first report. A zero
            // elapsed means the stage clock has just started (the first report
            // of a stage) — there is no measurement yet.
            if last_elapsed.is_zero() {
                return None;
            }
            last_elapsed.as_secs_f64() / last_done as f64
        } else {
            (last_elapsed.saturating_sub(first_elapsed)).as_secs_f64() / units as f64
        };

        let remaining = total - done;
        // `ceil` keeps a sub-second remainder visible and the `max` makes sure
        // a rate rounded down never renders "0 left" while work remains.
        Some((per_unit * remaining as f64).ceil().max(1.0) as u64)
    }
}

/// One-second emission gate. A forced emission (stage change, final update)
/// always passes and restarts the interval.
#[derive(Debug, Default)]
struct Throttle {
    last: Option<Instant>,
}

impl Throttle {
    fn allows(&mut self, now: Instant, force: bool) -> bool {
        if force {
            self.last = Some(now);
            return true;
        }
        match self.last {
            Some(last) if now.saturating_duration_since(last) < MIN_EMIT_INTERVAL => false,
            _ => {
                self.last = Some(now);
                true
            }
        }
    }
}

/// Everything the sink needs to know between reports.
#[derive(Debug)]
struct State {
    stage: SynthesisStage,
    /// Stage clock, armed by the stage's first report.
    started: Option<Instant>,
    estimator: EtaEstimator,
    throttle: Throttle,
    /// Last emitted `(stage, done, total)`, so a repeated report cannot emit
    /// the same event twice even when forced.
    last: Option<(SynthesisStage, u64, u64)>,
}

type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

struct Reporter {
    entry_id: EntryId,
    emit: Emitter,
    clock: Clock,
    /// Set once the run is cancelled or finished; every later report is a
    /// no-op.
    closed: AtomicBool,
    state: Mutex<State>,
}

/// Handle the synthesis pipeline uses to report one run's progress.
///
/// Cheap to clone (one `Arc`) and safe to call from the blocking synthesis and
/// encoder threads. [`ProgressSink::silent`] reports nothing, for runs with no
/// queue card to update.
#[derive(Clone)]
pub struct ProgressSink {
    reporter: Option<Arc<Reporter>>,
}

impl ProgressSink {
    /// Report `entry_id`'s progress through the app-wide event emitter.
    pub fn new(entry_id: EntryId, emit: Emitter) -> Self {
        Self::with_clock(entry_id, emit, Arc::new(Instant::now))
    }

    /// A sink that drops every report.
    pub fn silent() -> Self {
        Self { reporter: None }
    }

    fn with_clock(entry_id: EntryId, emit: Emitter, clock: Clock) -> Self {
        Self {
            reporter: Some(Arc::new(Reporter {
                entry_id,
                emit,
                clock,
                closed: AtomicBool::new(false),
                state: Mutex::new(State {
                    stage: SynthesisStage::Synthesizing,
                    started: None,
                    estimator: EtaEstimator::default(),
                    throttle: Throttle::default(),
                    last: None,
                }),
            })),
        }
    }

    /// Report `done` of `total` units finished in `stage`.
    ///
    /// The first report of a stage is always emitted (with `eta_sec: null`
    /// when nothing has been measured yet), as is the report that completes
    /// the stage; in between, at most one event per second leaves.
    pub fn report(&self, stage: SynthesisStage, done: u64, total: u64) {
        let Some(reporter) = &self.reporter else {
            return;
        };
        // A cancelled or finished run goes quiet at once: a blocking encode
        // thread outlives the aborted task and would otherwise keep emitting
        // into a card that no longer shows a run.
        if reporter.closed.load(Ordering::Relaxed) {
            return;
        }
        let now = (reporter.clock)();
        let mut state = reporter.state.lock();

        let stage_changed = state.stage != stage;
        if stage_changed {
            state.stage = stage;
            state.started = None;
            state.estimator.reset();
        }
        // The stage clock starts at the stage's first report, so the time the
        // engine spends loading a model is not charged to the first unit.
        let started = *state.started.get_or_insert(now);
        let elapsed = now.saturating_duration_since(started);
        let eta_sec = state.estimator.observe(done, total, elapsed);

        let current = (stage, done, total);
        if !stage_changed && state.last == Some(current) {
            return;
        }
        // `total == 0` means the producer has no plan to measure against: the
        // report completes the stage, so the throttle must not drop it.
        let complete = total == 0 || done >= total;
        if !state.throttle.allows(now, stage_changed || complete) {
            return;
        }
        state.last = Some(current);
        drop(state);

        let payload = SynthesisProgressPayload {
            entry_id: reporter.entry_id,
            stage,
            done,
            total,
            eta_sec,
        };
        let value = serde_json::to_value(&payload)
            .expect("synthesis_progress payload has only serializable fields");
        (reporter.emit)("synthesis_progress", value);
    }

    /// Stop emitting. Called when the run is cancelled or finishes, including
    /// the case where a blocking encode thread outlives its aborted task.
    pub fn close(&self) {
        if let Some(reporter) = &self.reporter {
            reporter.closed.store(true, Ordering::Relaxed);
        }
    }

    /// Whether the run is closed — cancelled or finished. Used by the cancel
    /// path's test; production code only calls [`Self::close`].
    pub fn is_closed(&self) -> bool {
        self.reporter
            .as_ref()
            .is_some_and(|reporter| reporter.closed.load(Ordering::Relaxed))
    }

    /// Whether `other` is this very run — lets the registry drop its own sink
    /// without removing a newer run's for the same entry.
    fn is_same_run(&self, other: &Self) -> bool {
        match (&self.reporter, &other.reporter) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }
}

/// Close `sink` and forget it in the per-entry registry, unless a newer run for
/// the same entry has replaced it in the meantime.
pub fn release_run(
    sinks: &Mutex<HashMap<EntryId, ProgressSink>>,
    entry_id: &EntryId,
    sink: &ProgressSink,
) {
    sink.close();
    let mut sinks = sinks.lock();
    if sinks
        .get(entry_id)
        .is_some_and(|held| held.is_same_run(sink))
    {
        sinks.remove(entry_id);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use std::sync::Arc;

    use super::*;

    /// A clock the test advances by hand, so no test waits on wall time.
    fn manual_clock() -> (Arc<Mutex<Instant>>, Clock) {
        let now = Arc::new(Mutex::new(Instant::now()));
        let handle = Arc::clone(&now);
        let clock: Clock = Arc::new(move || *handle.lock());
        (now, clock)
    }

    fn recording_emitter() -> (Emitter, Arc<Mutex<Vec<Value>>>) {
        let log: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&log);
        let emit: Emitter = Arc::new(move |name, payload| {
            assert_eq!(name, "synthesis_progress");
            sink.lock().push(payload);
        });
        (emit, log)
    }

    fn entry_id() -> EntryId {
        EntryId::nil()
    }

    // --- EtaEstimator ---

    #[test]
    fn estimate_is_unknown_before_the_first_unit() {
        let mut estimator = EtaEstimator::default();
        assert_eq!(estimator.observe(0, 10, Duration::from_secs(5)), None);
        assert_eq!(estimator.observe(0, 0, Duration::from_secs(5)), None);
    }

    #[test]
    fn estimate_uses_the_average_of_the_measured_units() {
        let mut estimator = EtaEstimator::default();
        // One chunk in 10 s; 9 chunks of the same size remain.
        assert_eq!(estimator.observe(1, 10, Duration::from_secs(10)), Some(90));
    }

    #[test]
    fn estimate_keeps_one_second_minimum_while_work_remains() {
        let mut estimator = EtaEstimator::default();
        // A rate far below one second per unit must not render "0 left".
        assert_eq!(
            estimator.observe(1_000, 1_001, Duration::from_millis(10)),
            Some(1)
        );
    }

    #[test]
    fn estimate_is_zero_once_the_stage_is_complete() {
        let mut estimator = EtaEstimator::default();
        assert_eq!(estimator.observe(10, 10, Duration::from_secs(20)), Some(0));
        assert_eq!(estimator.observe(11, 10, Duration::from_secs(21)), Some(0));
    }

    #[test]
    fn estimate_follows_the_recent_rate_not_the_initial_one() {
        let mut estimator = EtaEstimator::default();
        // The first chunk took 10 s, every later one only 1 s. With the rate
        // smoothed over recent steps the estimate must follow the cheap tail:
        // after 8 more chunks, 2 of 10 remain at ~1 s each.
        assert_eq!(estimator.observe(1, 10, Duration::from_secs(10)), Some(90));
        for done in 2..=9u64 {
            estimator.observe(done, 10, Duration::from_secs(10 + (done - 1)));
        }
        let estimate = estimator
            .observe(9, 10, Duration::from_secs(18))
            .expect("measured");
        assert!(
            estimate <= 2,
            "the smoothed rate should track the recent chunks, got {estimate} s"
        );
    }

    #[test]
    fn estimate_window_is_bounded() {
        let mut estimator = EtaEstimator::default();
        for done in 1..=50u64 {
            estimator.observe(done, 100, Duration::from_secs(done));
        }
        assert_eq!(estimator.samples.len(), ETA_WINDOW);
    }

    // --- Throttle ---

    #[test]
    fn throttle_allows_the_first_emission_and_one_per_interval() {
        let start = Instant::now();
        let mut throttle = Throttle::default();
        assert!(throttle.allows(start, false));
        assert!(!throttle.allows(start + Duration::from_millis(999), false));
        assert!(throttle.allows(start + Duration::from_secs(1), false));
        assert!(!throttle.allows(start + Duration::from_millis(1_500), false));
    }

    #[test]
    fn throttle_always_allows_a_forced_emission() {
        let start = Instant::now();
        let mut throttle = Throttle::default();
        assert!(throttle.allows(start, false));
        assert!(throttle.allows(start + Duration::from_millis(1), true));
        // The forced emission restarts the interval.
        assert!(!throttle.allows(start + Duration::from_millis(500), false));
    }

    // --- ProgressSink ---

    /// Test-side aliases keep the tuple below readable (and clippy quiet).
    type ManualClock = Arc<Mutex<Instant>>;
    type EmittedEvents = Arc<Mutex<Vec<Value>>>;

    fn sink_with_clock() -> (ProgressSink, ManualClock, EmittedEvents) {
        let (now, clock) = manual_clock();
        let (emit, log) = recording_emitter();
        (ProgressSink::with_clock(entry_id(), emit, clock), now, log)
    }

    fn advance(now: &Arc<Mutex<Instant>>, millis: u64) {
        *now.lock() += Duration::from_millis(millis);
    }

    #[test]
    fn first_report_carries_the_stage_without_an_estimate() {
        let (sink, _now, log) = sink_with_clock();

        sink.report(SynthesisStage::Synthesizing, 0, 42);

        let events = log.lock();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["entry_id"], entry_id().to_string());
        assert_eq!(events[0]["stage"], "synthesizing");
        assert_eq!(events[0]["done"], 0);
        assert_eq!(events[0]["total"], 42);
        assert!(events[0]["eta_sec"].is_null());
    }

    #[test]
    fn reports_within_a_second_are_throttled_away() {
        let (sink, now, log) = sink_with_clock();
        sink.report(SynthesisStage::Synthesizing, 1, 10);

        advance(&now, 400);
        sink.report(SynthesisStage::Synthesizing, 2, 10);
        advance(&now, 400);
        sink.report(SynthesisStage::Synthesizing, 3, 10);

        assert_eq!(log.lock().len(), 1, "only the first report leaves");
    }

    #[test]
    fn a_report_after_the_interval_carries_the_estimate() {
        let (sink, now, log) = sink_with_clock();
        sink.report(SynthesisStage::Synthesizing, 1, 10);

        advance(&now, 1_000);
        sink.report(SynthesisStage::Synthesizing, 2, 10);

        let events = log.lock();
        assert_eq!(events.len(), 2);
        // Two chunks in one second each, eight left.
        assert_eq!(events[1]["eta_sec"], 8);
    }

    #[test]
    fn a_stage_change_is_emitted_immediately_with_a_fresh_estimate() {
        let (sink, now, log) = sink_with_clock();
        sink.report(SynthesisStage::Synthesizing, 5, 10);
        advance(&now, 500);

        sink.report(SynthesisStage::Saving, 0, 100);

        let events = log.lock();
        assert_eq!(events.len(), 2);
        assert_eq!(events[1]["stage"], "saving");
        assert!(events[1]["eta_sec"].is_null());
    }

    #[test]
    fn the_final_report_is_never_throttled_away() {
        let (sink, now, log) = sink_with_clock();
        sink.report(SynthesisStage::Saving, 1, 3);
        advance(&now, 100);
        sink.report(SynthesisStage::Saving, 2, 3);

        advance(&now, 100);
        sink.report(SynthesisStage::Saving, 3, 3);

        let events = log.lock();
        assert_eq!(events.len(), 2, "the completing report passes the throttle");
        assert_eq!(events[1]["done"], 3);
        assert_eq!(events[1]["eta_sec"], 0);
    }

    #[test]
    fn a_repeated_report_emits_once() {
        let (sink, now, log) = sink_with_clock();
        sink.report(SynthesisStage::Saving, 3, 3);
        advance(&now, 5_000);
        sink.report(SynthesisStage::Saving, 3, 3);

        assert_eq!(log.lock().len(), 1);
    }

    #[test]
    fn a_silent_sink_reports_nothing() {
        // No emitter at all: a report must be a no-op, not a panic.
        ProgressSink::silent().report(SynthesisStage::Synthesizing, 1, 2);
    }
    #[test]
    fn the_stage_clock_starts_at_the_first_report_not_at_construction() {
        let (sink, now, log) = sink_with_clock();
        // The engine spends 30 s loading the model before the first chunk.
        advance(&now, 30_000);

        sink.report(SynthesisStage::Synthesizing, 1, 10);
        advance(&now, 1_000);
        sink.report(SynthesisStage::Synthesizing, 2, 10);

        let events = log.lock();
        assert!(events[0]["eta_sec"].is_null());
        // Two chunks in one measured second, eight left: the model load must
        // not inflate the estimate.
        assert_eq!(events[1]["eta_sec"], 8);
    }

    #[test]
    fn a_zero_total_report_is_never_throttled_away() {
        let (sink, now, log) = sink_with_clock();
        sink.report(SynthesisStage::Synthesizing, 0, 0);
        advance(&now, 100);
        sink.report(SynthesisStage::Synthesizing, 1, 0);

        let events = log.lock();
        assert_eq!(events.len(), 2, "an unknown plan still reports completion");
        assert!(events[1]["eta_sec"].is_null());
    }

    #[test]
    fn close_stops_every_further_report() {
        let (sink, now, log) = sink_with_clock();
        sink.report(SynthesisStage::Saving, 1, 10);
        sink.close();
        advance(&now, 5_000);

        sink.report(SynthesisStage::Saving, 2, 10);
        sink.report(SynthesisStage::Saving, 10, 10);

        assert_eq!(log.lock().len(), 1, "a closed run must go quiet");
    }

    #[test]
    fn release_run_keeps_a_newer_runs_sink() {
        let (old, _old_clock, _old_log) = sink_with_clock();
        let (new, _new_clock, _new_log) = sink_with_clock();
        let sinks = Mutex::new(HashMap::from([(entry_id(), new.clone())]));

        release_run(&sinks, &entry_id(), &old);
        assert!(
            sinks.lock().contains_key(&entry_id()),
            "a stale reaper must not drop a newer run's sink"
        );

        release_run(&sinks, &entry_id(), &new);
        assert!(sinks.lock().is_empty());
    }

    #[test]
    fn payload_serializes_to_the_spec_wire_shape() {
        let payload = SynthesisProgressPayload {
            entry_id: entry_id(),
            stage: SynthesisStage::Saving,
            done: 3,
            total: 9,
            eta_sec: Some(42),
        };

        assert_eq!(
            serde_json::to_value(&payload).expect("serializable"),
            json!({
                "entry_id": entry_id().to_string(),
                "stage": "saving",
                "done": 3,
                "total": 9,
                "eta_sec": 42,
            })
        );
    }
}
