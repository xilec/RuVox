//! Proves the harness exists before an engine implements the trait: a stub
//! engine that loads nothing and emits nothing fails every guarantee with a
//! readable report instead of passing silently.

mod common;

use common::Stub;
use tts_engine::conformance::{
    Report, g1_output_format_and_rate, g2_accounting_and_completeness, g3_engine_owned_processing,
    g4_progressive_emission, g5_cancellation, g6_validation_order, g7_voices, g8_input_contract,
    g9_sink_contract, g10_threading, g11_bundle_integrity, g12_no_panics,
    t1_word_shape_and_codepoints, t2_audio_parity, t3_cancellation, t4_progress_accounting,
};

/// Runs one rule against the stub and asserts it fails with a usable report.
fn expect_failure(rule: fn(&mut Stub) -> std::result::Result<(), Report>, id: &str) {
    let mut engine = Stub;
    let report = rule(&mut engine).expect_err("the stub engine breaks every guarantee");
    assert_eq!(report.guarantee(), id);
    assert!(
        report.scenario_count() > 0,
        "{id}: the rule ran no scenario"
    );
    assert!(
        report.failure_count() > 0,
        "{id}: the stub passed every scenario"
    );
    assert!(
        report.failure_count() <= report.scenario_count(),
        "{id}: more failures than scenarios"
    );
    let rendered = report.render();
    assert!(
        rendered.starts_with(&format!("[{id}] ")),
        "{id}: the report does not name the rule: {rendered}"
    );
    eprintln!("{rendered}\n");
}

#[test]
fn every_guarantee_fails_for_a_stub_engine() {
    expect_failure(g1_output_format_and_rate::<Stub>, "G1");
    expect_failure(g2_accounting_and_completeness::<Stub>, "G2");
    expect_failure(g3_engine_owned_processing::<Stub>, "G3");
    expect_failure(g4_progressive_emission::<Stub>, "G4");
    expect_failure(g5_cancellation::<Stub>, "G5");
    expect_failure(g6_validation_order::<Stub>, "G6");
    expect_failure(g7_voices::<Stub>, "G7");
    expect_failure(g8_input_contract::<Stub>, "G8");
    expect_failure(g9_sink_contract::<Stub>, "G9");
    expect_failure(g10_threading::<Stub>, "G10");
    expect_failure(g11_bundle_integrity::<Stub>, "G11");
    expect_failure(g12_no_panics::<Stub>, "G12");
}

/// G3 has two scenarios; the stub fails both, and the pause scenario must stay
/// one of them — otherwise a rule that silently skipped the pause check would
/// pass this test.
#[test]
fn g3_reports_the_paragraph_pause_scenario() {
    let mut engine = Stub;
    let report = g3_engine_owned_processing(&mut engine).expect_err("the stub inserts no pause");
    let rendered = report.render();
    assert!(
        rendered.contains("scenario \"paragraph pause\""),
        "G3 must fail the pause scenario, not only the markup one: {rendered}"
    );
}

/// The optional timed rules fail for a stub too, so they cannot pass by doing
/// nothing. The `expect_failure` helper is reused for all four ids.
#[test]
fn every_timed_guarantee_fails_for_a_stub_engine() {
    expect_failure(t1_word_shape_and_codepoints::<Stub>, "T1");
    expect_failure(t2_audio_parity::<Stub>, "T2");
    expect_failure(t3_cancellation::<Stub>, "T3");
    expect_failure(t4_progress_accounting::<Stub>, "T4");
}
