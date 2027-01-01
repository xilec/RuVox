use super::synthesis::*;
use super::*;
use crate::storage::test_util::make_service;
use crate::tts::progress::ProgressSink;
use std::path::Path;
use test_case::test_case;

// ── model bundle inventory ───────────────────────────────────────────────

#[test]
fn bundle_row_offers_deletion_for_a_corrupt_directory_but_not_the_active_bundle() {
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::write(dir.path().join("broken"), b"x").unwrap();

    let inactive = bundle_row(
        model_lifecycle::SILERO_NATIVE,
        dir.path(),
        EngineKind::TeraTts,
    );
    assert!(!inactive.installed);
    assert_eq!(inactive.installed_bytes, 1);
    assert!(inactive.deletable);

    let active = bundle_row(
        model_lifecycle::SILERO_NATIVE,
        dir.path(),
        EngineKind::SileroNative,
    );
    assert!(!active.deletable);
}

#[test]
fn active_bundle_only_blocks_replacing_an_installed_bundle() {
    assert!(bundle_update_blocked(true, true));
    assert!(!bundle_update_blocked(false, true));
    assert!(!bundle_update_blocked(true, false));
    assert!(!bundle_update_blocked(false, false));
}

// ── apply_config_patch ──────────────────────────────────────────────────

#[test]
fn apply_configured_text_settings_maps_config_values() {
    use crate::pipeline::EnglishReading;
    use crate::pipeline::normalizers::code_blocks::CodeBlockMode;
    use crate::pipeline::normalizers::images::ImageMode;

    let pipeline = Arc::new(Mutex::new(TTSPipeline::new()));
    let config = UIConfig {
        code_block_mode: "read".to_string(),
        image_mode: "skip".to_string(),
        english_reading: "narrated".to_string(),
        ..UIConfig::default()
    };
    apply_configured_text_settings(&pipeline, &config);
    assert_eq!(pipeline.lock().code_block_mode(), CodeBlockMode::Full);
    assert_eq!(pipeline.lock().image_mode(), ImageMode::Skip);
    assert_eq!(pipeline.lock().english_reading(), EnglishReading::Narrated);

    // The legacy alias and unknown values resolve to the defaults.
    let config = UIConfig {
        code_block_mode: "skip".to_string(),
        image_mode: "loud".to_string(),
        english_reading: "bilingual".to_string(),
        ..UIConfig::default()
    };
    apply_configured_text_settings(&pipeline, &config);
    assert_eq!(pipeline.lock().code_block_mode(), CodeBlockMode::Brief);
    assert_eq!(pipeline.lock().image_mode(), ImageMode::Describe);
    assert_eq!(pipeline.lock().english_reading(), EnglishReading::Auto);
}

/// Every `UIConfigPatch` field, in isolation: set to a value distinct
/// from `UIConfig::default()` and confirm it lands, and nothing else
/// changes as a side effect. Table-driven so adding a 16th field later
/// only needs a new entry, not a new copy-pasted test function.
#[test]
fn apply_config_patch_applies_each_field_in_isolation() {
    // Compile-time guard: exhaustive destructuring (no `..`) breaks the
    // build when a field is added to `UIConfigPatch`, forcing the table
    // below (and `apply_config_patch` itself) to be extended in step.
    let UIConfigPatch {
        speaker: _,
        sample_rate: _,
        speech_rate: _,
        notify_on_ready: _,
        notify_on_error: _,
        text_format: _,
        max_cache_size_mb: _,
        code_block_mode: _,
        image_mode: _,
        english_reading: _,
        reading_width: _,
        reading_scale: _,
        theme: _,
        window_geometry: _,
        preview_dialog_enabled: _,
        hide_to_tray_on_close: _,
        media_keys_enabled: _,
        important_entries_on_top: _,
        engine: _,
        teratts_voice: _,
        gigaedge_voice: _,
        language: _,
        import_asset_mode: _,
    } = UIConfigPatch::default();

    struct Case {
        field: &'static str,
        patch: UIConfigPatch,
    }

    let cases = vec![
        Case {
            field: "speaker",
            patch: UIConfigPatch {
                speaker: Some("helga".to_string()),
                ..Default::default()
            },
        },
        Case {
            field: "sample_rate",
            patch: UIConfigPatch {
                sample_rate: Some(16000),
                ..Default::default()
            },
        },
        Case {
            field: "speech_rate",
            patch: UIConfigPatch {
                speech_rate: Some(1.5),
                ..Default::default()
            },
        },
        Case {
            field: "notify_on_ready",
            patch: UIConfigPatch {
                notify_on_ready: Some(false),
                ..Default::default()
            },
        },
        Case {
            field: "notify_on_error",
            patch: UIConfigPatch {
                notify_on_error: Some(false),
                ..Default::default()
            },
        },
        Case {
            field: "text_format",
            patch: UIConfigPatch {
                text_format: Some("markdown".to_string()),
                ..Default::default()
            },
        },
        Case {
            field: "max_cache_size_mb",
            patch: UIConfigPatch {
                max_cache_size_mb: Some(1000),
                ..Default::default()
            },
        },
        Case {
            field: "code_block_mode",
            patch: UIConfigPatch {
                code_block_mode: Some("read".to_string()),
                ..Default::default()
            },
        },
        Case {
            field: "image_mode",
            patch: UIConfigPatch {
                image_mode: Some("skip".to_string()),
                ..Default::default()
            },
        },
        Case {
            field: "english_reading",
            patch: UIConfigPatch {
                english_reading: Some("narrated".to_string()),
                ..Default::default()
            },
        },
        Case {
            field: "reading_width",
            patch: UIConfigPatch {
                reading_width: Some("wide".to_string()),
                ..Default::default()
            },
        },
        Case {
            field: "reading_scale",
            patch: UIConfigPatch {
                reading_scale: Some(150),
                ..Default::default()
            },
        },
        Case {
            field: "theme",
            patch: UIConfigPatch {
                theme: Some("dark".to_string()),
                ..Default::default()
            },
        },
        Case {
            field: "preview_dialog_enabled",
            patch: UIConfigPatch {
                preview_dialog_enabled: Some(false),
                ..Default::default()
            },
        },
        Case {
            field: "hide_to_tray_on_close",
            patch: UIConfigPatch {
                hide_to_tray_on_close: Some(true),
                ..Default::default()
            },
        },
        Case {
            field: "media_keys_enabled",
            patch: UIConfigPatch {
                media_keys_enabled: Some(false),
                ..Default::default()
            },
        },
        Case {
            field: "important_entries_on_top",
            patch: UIConfigPatch {
                important_entries_on_top: Some(false),
                ..Default::default()
            },
        },
        Case {
            field: "engine",
            patch: UIConfigPatch {
                engine: Some("silero".to_string()),
                ..Default::default()
            },
        },
        Case {
            field: "gigaedge_voice",
            patch: UIConfigPatch {
                gigaedge_voice: Some("voice_1".to_string()),
                ..Default::default()
            },
        },
        Case {
            field: "import_asset_mode",
            patch: UIConfigPatch {
                import_asset_mode: Some("copy".to_string()),
                ..Default::default()
            },
        },
    ];

    for case in cases {
        let mut config = UIConfig::default();
        let before = serde_json::to_value(&config).unwrap();

        apply_config_patch(&mut config, case.patch);

        let after = serde_json::to_value(&config).unwrap();
        let before_obj = before.as_object().unwrap();
        let after_obj = after.as_object().unwrap();

        let changed: Vec<&String> = before_obj
            .keys()
            .filter(|k| before_obj[*k] != after_obj[*k])
            .collect();

        assert_eq!(
            changed,
            vec![case.field],
            "patching {} should change exactly that field",
            case.field
        );
    }
}

/// Reading typography is not a plain assignment: an unknown width
/// canonicalizes to `"narrow"` and out-of-range scales clamp to 80–200,
/// while in-range values pass through unchanged.
#[test]
fn apply_config_patch_canonicalizes_reading_typography() {
    let mut config = UIConfig::default();
    apply_config_patch(
        &mut config,
        UIConfigPatch {
            reading_width: Some("huge".to_string()),
            reading_scale: Some(25),
            ..Default::default()
        },
    );
    assert_eq!(config.reading_width, "narrow");
    assert_eq!(config.reading_scale, 80);

    apply_config_patch(
        &mut config,
        UIConfigPatch {
            reading_width: Some("wide".to_string()),
            reading_scale: Some(900),
            ..Default::default()
        },
    );
    assert_eq!(config.reading_width, "wide");
    assert_eq!(config.reading_scale, 200);

    // In-range values are stored as-is; storage does not snap to the ladder.
    apply_config_patch(
        &mut config,
        UIConfigPatch {
            reading_scale: Some(93),
            ..Default::default()
        },
    );
    assert_eq!(config.reading_scale, 93);
}

/// `window_geometry` is `Option<Option<[i32; 4]>>` in the patch: the outer
/// `Option` says whether the patch touches the field at all, the inner
/// one says whether the new value is "set" or "cleared". Distinct enough
/// from the other fields to warrant its own cases rather than a table row.
#[test]
fn apply_config_patch_window_geometry_set_and_clear() {
    // Absent from the patch (outer None) -> old value untouched.
    let mut config = UIConfig {
        window_geometry: Some([1, 2, 3, 4]),
        ..UIConfig::default()
    };
    apply_config_patch(&mut config, UIConfigPatch::default());
    assert_eq!(config.window_geometry, Some([1, 2, 3, 4]));

    // Patch sets a new geometry (outer Some, inner Some).
    let mut config = UIConfig::default();
    assert_eq!(config.window_geometry, None);
    apply_config_patch(
        &mut config,
        UIConfigPatch {
            window_geometry: Some(Some([10, 20, 30, 40])),
            ..Default::default()
        },
    );
    assert_eq!(config.window_geometry, Some([10, 20, 30, 40]));

    // Patch explicitly clears geometry (outer Some, inner None).
    let mut config = UIConfig {
        window_geometry: Some([5, 6, 7, 8]),
        ..UIConfig::default()
    };
    apply_config_patch(
        &mut config,
        UIConfigPatch {
            window_geometry: Some(None),
            ..Default::default()
        },
    );
    assert_eq!(config.window_geometry, None);
}

/// An all-`None` patch (the wire format for "nothing changed") must leave
/// every field exactly as it was, even when the config already diverges
/// from `UIConfig::default()`.
#[test]
fn apply_config_patch_all_none_leaves_config_untouched() {
    let mut config = UIConfig {
        speaker: "helga".to_string(),
        sample_rate: 16000,
        speech_rate: 1.5,
        notify_on_ready: false,
        notify_on_error: false,
        text_format: "markdown".to_string(),
        max_cache_size_mb: 1000,
        code_block_mode: "skip".to_string(),
        image_mode: "describe_link".to_string(),
        english_reading: "narrated".to_string(),
        reading_width: "wide".to_string(),
        reading_scale: 150,
        theme: "dark".to_string(),
        window_geometry: Some([1, 2, 3, 4]),
        preview_dialog_enabled: false,
        hide_to_tray_on_close: true,
        media_keys_enabled: false,
        important_entries_on_top: true,
        engine: "silero".to_string(),
        piper_voice: "irina".to_string(),
        teratts_voice: "ru_m5".to_string(),
        gigaedge_voice: "voice_2".to_string(),
        language: "ru".to_string(),
        import_asset_mode: "copy".to_string(),
    };
    let before = serde_json::to_value(&config).unwrap();

    apply_config_patch(&mut config, UIConfigPatch::default());

    let after = serde_json::to_value(&config).unwrap();
    assert_eq!(before, after);
}

// ── parse_entry_id ───────────────────────────────────────────────────────

/// Assert that `err` is a `CommandError::NotFound` with the expected code.
fn assert_not_found(err: CommandError, expected_code: &str) {
    match err {
        CommandError::NotFound { code, .. } => assert_eq!(code, expected_code),
        other => panic!("expected NotFound, got {other:?}"),
    }
}

/// Well-formed UUID strings round-trip: `parse_entry_id` returns the same
/// UUID `Uuid::parse_str` would. Covers the nil UUID and a v4-shaped value.
#[test_case("00000000-0000-0000-0000-000000000000"; "nil")]
#[test_case("550e8400-e29b-41d4-a716-446655440000"; "v4")]
fn parse_entry_id_accepts_valid(input: &str) {
    let parsed = parse_entry_id(input).unwrap();
    assert_eq!(parsed, uuid::Uuid::parse_str(input).unwrap());
}

/// Malformed ids are rejected as `CommandError::NotFound` with code
/// `entry.id_invalid` (the input travels in `params`, the parse error
/// detail in `message`). Trailing whitespace is significant: the parser
/// does not trim.
#[test_case(""; "empty")]
#[test_case("not-a-uuid"; "garbage")]
#[test_case("00000000-0000-0000-0000-000000000000 "; "trailing_whitespace")]
fn parse_entry_id_rejects(input: &str) {
    assert_not_found(parse_entry_id(input).unwrap_err(), "entry.id_invalid");
}

// ── char_mapping_to_entries ──────────────────────────────────────────────

#[test]
fn char_mapping_to_entries_normal_case_preserves_order() {
    // Deliberately out-of-order orig ranges: the function must emit
    // entries in char_map iteration order (by norm index), not sorted by
    // orig_start.
    let mapping = CharMapping {
        original: "orig".to_string(),
        transformed: "abc".to_string(),
        char_map: vec![(5, 6), (0, 1), (3, 4)],
    };

    let entries = char_mapping_to_entries(&mapping);
    assert_eq!(entries.len(), 3);

    assert_eq!(entries[0].norm_start, 0);
    assert_eq!(entries[0].norm_end, 1);
    assert_eq!(entries[0].orig_start, 5);
    assert_eq!(entries[0].orig_end, 6);

    assert_eq!(entries[1].norm_start, 1);
    assert_eq!(entries[1].norm_end, 2);
    assert_eq!(entries[1].orig_start, 0);
    assert_eq!(entries[1].orig_end, 1);

    assert_eq!(entries[2].norm_start, 2);
    assert_eq!(entries[2].norm_end, 3);
    assert_eq!(entries[2].orig_start, 3);
    assert_eq!(entries[2].orig_end, 4);
}

#[test]
fn char_mapping_to_entries_empty_char_map_yields_empty_entries() {
    let mapping = CharMapping {
        original: String::new(),
        transformed: String::new(),
        char_map: vec![],
    };
    assert!(char_mapping_to_entries(&mapping).is_empty());
}

// ── CommandError::from conversions ────────────────────────────────────────

/// `From<StorageError>`: `NotFound` maps to the `not_found` type with the
/// entry id in `params`, every other variant to `storage_error` with the
/// source error's `Display` as the raw fallback `message`. Empty params
/// and absent detail are omitted from the wire format.
#[test_case(
        StorageError::NotFound(uuid::Uuid::nil()),
        json!({
            "type": "not_found",
            "code": "entry.not_found",
            "params": ["00000000-0000-0000-0000-000000000000"],
        });
        "not_found_carries_id"
    )]
#[test_case(
        StorageError::NoDataDir,
        json!({
            "type": "storage_error",
            "code": "storage.failure",
            "message": "per-user data dir unavailable (dirs resolution returned None)",
        });
        "other_variant"
    )]
fn command_error_from_storage(source: StorageError, expected: serde_json::Value) {
    let err: CommandError = source.into();
    assert_eq!(serde_json::to_value(&err).unwrap(), expected);
}

/// `From<TtsError>`: every variant maps to `synthesis_error` with code
/// `synthesis.failed` and the source error's `Display` as the raw
/// fallback `message`.
#[test_case(TtsError::Died, "ttsd subprocess has exited"; "died")]
#[test_case(
        TtsError::Ttsd {
            code: "voice_not_installed".to_string(),
            message: "voice xenia missing".to_string(),
        },
        "ttsd error [voice_not_installed]: voice xenia missing";
        "ttsd_preserves_code_and_message"
    )]
fn command_error_from_tts(source: TtsError, expected_message: &str) {
    let err: CommandError = source.into();
    let value = serde_json::to_value(&err).unwrap();
    assert_eq!(
        value,
        json!({
            "type": "synthesis_error",
            "code": "synthesis.failed",
            "message": expected_message,
        })
    );
}

// ── serde: CleanupMode / ClearCacheArgs ───────────────────────────────────

/// Accepted `CleanupMode` payloads deserialize to the right variant:
/// `size_limit` carries `target_mb` (mapped to `Some`), `all` has no
/// payload (mapped to `None`).
#[test_case(json!({ "mode": "size_limit", "target_mb": 250 }) => Some(250); "size_limit")]
#[test_case(json!({ "mode": "all" }) => None; "all")]
fn cleanup_mode_deserializes(value: serde_json::Value) -> Option<u32> {
    match serde_json::from_value::<CleanupMode>(value).unwrap() {
        CleanupMode::SizeLimit { target_mb } => Some(target_mb),
        CleanupMode::All => None,
    }
}

/// Malformed `mode` tags are rejected: the Rust variant name `SizeLimit`
/// (the tag is `rename_all = "snake_case"`) and any unknown tag are both
/// invalid on the wire.
#[test_case(json!({ "mode": "SizeLimit", "target_mb": 250 }); "pascal_case_variant_name")]
#[test_case(json!({ "mode": "bogus" }); "unknown_tag")]
fn cleanup_mode_rejects(value: serde_json::Value) {
    assert!(serde_json::from_value::<CleanupMode>(value).is_err());
}

#[test]
fn clear_cache_args_delete_texts_defaults_to_false_when_omitted() {
    let args: ClearCacheArgs =
        serde_json::from_value(json!({ "mode": { "mode": "all" } })).unwrap();
    assert!(!args.delete_texts);
    assert!(matches!(args.mode, CleanupMode::All));
}

#[test]
fn clear_cache_args_round_trips_explicit_delete_texts() {
    let args: ClearCacheArgs = serde_json::from_value(json!({
        "mode": { "mode": "size_limit", "target_mb": 42 },
        "delete_texts": true,
    }))
    .unwrap();
    assert!(args.delete_texts);
    match args.mode {
        CleanupMode::SizeLimit { target_mb } => assert_eq!(target_mb, 42),
        CleanupMode::All => panic!("expected SizeLimit"),
    }
}

// ── preview_normalize ────────────────────────────────────────────────────

/// The preview returns the normalized text together with a char mapping
/// whose `transformed` matches the returned text and whose `char_map`
/// covers every codepoint of it (the `CharMapping` invariant).
#[tokio::test]
async fn preview_normalization_returns_normalized_text_and_mapping() {
    let pipeline = Arc::new(Mutex::new(TTSPipeline::new()));
    let input = "Привет, мир 42!".to_string();

    let (normalized, mapping) = preview_normalization(
        pipeline,
        input.clone(),
        &crate::tts::profiles::SILERO_PROFILE,
    )
    .await
    .unwrap();

    assert!(!normalized.is_empty());
    assert_eq!(mapping.original, input);
    assert_eq!(mapping.transformed, normalized);
    assert_eq!(mapping.char_map.len(), normalized.chars().count());
}

/// The preview must show what the active engine will actually speak, so it
/// takes that engine's profile rather than the reference one.
#[tokio::test]
async fn preview_normalization_uses_the_profile_it_is_given() {
    let pipeline = Arc::new(Mutex::new(TTSPipeline::new()));
    let (native, _) = preview_normalization(
        Arc::clone(&pipeline),
        "Kubernetes кластер".to_string(),
        &crate::tts::profiles::NATIVE_EN_PROFILE,
    )
    .await
    .unwrap();
    assert_eq!(native, "Kubernetes кластер");

    let (reference, _) = preview_normalization(
        pipeline,
        "Kubernetes кластер".to_string(),
        &crate::tts::profiles::SILERO_PROFILE,
    )
    .await
    .unwrap();
    assert_eq!(reference, "кубернетис кластер");
}

/// Unlike `run_normalization` (which flags empty input as
/// `SynthesisError::EmptyText`), the preview path must not fail on empty
/// text — the dialog shows whatever the pipeline produced.
#[tokio::test]
async fn preview_normalization_allows_empty_text() {
    let pipeline = Arc::new(Mutex::new(TTSPipeline::new()));
    let (normalized, _mapping) = preview_normalization(
        pipeline,
        String::new(),
        &crate::tts::profiles::SILERO_PROFILE,
    )
    .await
    .unwrap();
    assert!(normalized.is_empty());
}

// ── get_entry ────────────────────────────────────────────────────────────

/// A well-formed UUID that is not in the history resolves to `Ok(None)`
/// (serialized as `null` on the wire), not to an error.
#[test]
fn lookup_entry_returns_none_for_unknown_valid_id() {
    let (storage, _dir) = make_service();
    let id = uuid::Uuid::new_v4().to_string();

    let result = lookup_entry(&storage, &id).unwrap();
    assert!(result.is_none());
}

/// Sanity counterpart to the miss case: an existing id round-trips to the
/// stored entry.
#[test]
fn lookup_entry_returns_entry_for_known_id() {
    let (storage, _dir) = make_service();
    let entry = storage.add_entry("привет".to_string()).unwrap();

    let found = lookup_entry(&storage, &entry.id.to_string())
        .unwrap()
        .expect("entry just added must be found");
    assert_eq!(found.id, entry.id);
    assert_eq!(found.original_text, "привет");
}

// ── get_timestamps ───────────────────────────────────────────────────────

/// An entry that exists but has no timestamps file on disk yields the
/// documented empty result: `load_timestamps` returns `None`, which the
/// command maps to an empty vector via `unwrap_or_default`.
#[test]
fn load_timestamps_for_entry_returns_empty_vec_when_no_timestamps_file() {
    let (storage, _dir) = make_service();
    let entry = storage.add_entry("текст без аудио".to_string()).unwrap();

    let timestamps = load_timestamps_for_entry(&storage, &entry.id.to_string()).unwrap();
    assert!(timestamps.is_empty());
}

/// An unknown (but well-formed) id is rejected as `not_found` before any
/// file lookup happens.
#[test]
fn load_timestamps_for_entry_errors_for_unknown_id() {
    let (storage, _dir) = make_service();
    let id = uuid::Uuid::new_v4().to_string();

    let err = load_timestamps_for_entry(&storage, &id).unwrap_err();
    assert_not_found(err, "entry.not_found");
}

// ── synthesize_audio: voice selection and retry gate follow the active engine ──

use async_trait::async_trait;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::tts::supervisor::test_helpers::recording_emitter;
use tempfile::TempDir;

/// Fake engine that records every `voice` argument it is called with.
/// `kind` reports whichever engine the test wants to simulate as active
/// (mimicking the `EngineSwitcher` after a startup fallback);
/// `fail_first_call` makes the first `synthesize` fail the way an engine
/// engine with missing voice files does.
struct RecordingEngine {
    kind: EngineKind,
    voices: std::sync::Mutex<Vec<String>>,
    fail_first_call: AtomicBool,
}

impl RecordingEngine {
    fn new(kind: EngineKind) -> Self {
        Self {
            kind,
            voices: std::sync::Mutex::new(Vec::new()),
            fail_first_call: AtomicBool::new(false),
        }
    }

    fn recorded_voices(&self) -> Vec<String> {
        self.voices.lock().unwrap().clone()
    }
}

#[async_trait]
impl TtsEngine for RecordingEngine {
    fn kind(&self) -> EngineKind {
        self.kind
    }

    async fn warmup(&self) -> Result<(), TtsError> {
        Ok(())
    }

    async fn spawn_initial_warmup(&self) {}

    async fn synthesize(
        &self,
        _text: String,
        voice: String,
        _sample_rate: u32,
        _out_wav: String,
        _char_mapping: Option<Vec<CharMappingEntry>>,
    ) -> Result<SynthesizeOutput, TtsError> {
        self.voices.lock().unwrap().push(voice);
        if self.fail_first_call.swap(false, Ordering::SeqCst) {
            return Err(TtsError::Ttsd {
                code: "voice_not_installed".to_string(),
                message: "voice not installed".to_string(),
            });
        }
        Ok(SynthesizeOutput {
            timestamps: Vec::new(),
            duration_sec: 1.0,
            ..Default::default()
        })
    }

    async fn shutdown(&self) -> Result<(), TtsError> {
        Ok(())
    }
}

fn empty_mapping() -> CharMapping {
    CharMapping {
        original: String::new(),
        transformed: String::new(),
        char_map: vec![],
    }
}

/// Persist the config a fresh-install session would have: the default
/// `silero_native` engine plus per-engine voice ids.
fn persist_config(storage: &StorageService, engine: &str) {
    storage
        .save_config(&UIConfig {
            engine: engine.to_string(),
            piper_voice: "ruslan".to_string(),
            speaker: "aidar".to_string(),
            ..UIConfig::default()
        })
        .unwrap();
}

/// An active Silero Native engine gets the Silero `speaker`, even when the
/// persisted config still names the legacy `piper` engine.
#[tokio::test]
async fn synthesize_audio_on_silero_native_uses_speaker_even_with_piper_config() {
    let (storage, _dir) = make_service();
    persist_config(&storage, "piper");
    let engine = RecordingEngine::new(EngineKind::SileroNative);
    let (_emitter, _log) = recording_emitter();
    let _voices_dir = TempDir::new().unwrap();
    let entered = Mutex::new(HashSet::new());
    let preview_lock = tokio::sync::Mutex::new(());

    let outcome = synthesize_audio(
        &engine,
        &storage,
        &entered,
        &preview_lock,
        &uuid::Uuid::new_v4(),
        "текст".to_string(),
        Vec::new(),
        &empty_mapping(),
        ProgressSink::silent(),
    )
    .await
    .unwrap();

    assert_eq!(engine.recorded_voices(), vec!["aidar"]);
    assert_eq!(outcome.voice, "aidar");
}

/// TeraTTS has its own voice namespace (`ru_m5`, `ru_f1`, …), so the
/// resolved voice must come from `config.teratts_voice`, not the Silero
/// speaker or the Piper voice.
#[tokio::test]
async fn synthesize_audio_on_teratts_uses_teratts_voice() {
    let (storage, _dir) = make_service();
    storage
        .save_config(&UIConfig {
            engine: "teratts".to_string(),
            teratts_voice: "ru_f1".to_string(),
            piper_voice: "ruslan".to_string(),
            speaker: "aidar".to_string(),
            ..UIConfig::default()
        })
        .unwrap();
    let engine = RecordingEngine::new(EngineKind::TeraTts);
    let (_emitter, _log) = recording_emitter();
    let _voices_dir = TempDir::new().unwrap();
    let entered = Mutex::new(HashSet::new());
    let preview_lock = tokio::sync::Mutex::new(());

    let outcome = synthesize_audio(
        &engine,
        &storage,
        &entered,
        &preview_lock,
        &uuid::Uuid::new_v4(),
        "текст".to_string(),
        Vec::new(),
        &empty_mapping(),
        ProgressSink::silent(),
    )
    .await
    .unwrap();

    assert_eq!(engine.recorded_voices(), vec!["ru_f1"]);
    assert_eq!(outcome.voice, "ru_f1");
}

/// GigaEdge has its own voice namespace (`voice_1`, `voice_2`), so the
/// resolved voice must come from `config.gigaedge_voice` even when another
/// engine's voice is selected in the same config.
#[test]
fn voice_for_engine_gigaedge_uses_gigaedge_voice() {
    let config = UIConfig {
        engine: "gigaedge".to_string(),
        gigaedge_voice: "voice_1".to_string(),
        teratts_voice: "ru_f1".to_string(),
        piper_voice: "ruslan".to_string(),
        speaker: "aidar".to_string(),
        ..UIConfig::default()
    };
    assert_eq!(voice_for_engine(EngineKind::GigaEdge, &config), "voice_1");
}

/// Seed a ready entry with a stored audio file: set `audio_path` and
/// write `audio/<name>` under the storage data dir.
fn seed_audio_entry(storage: &StorageService, audio_name: &str, contents: &[u8]) -> EntryId {
    let mut entry = storage.add_entry("текст".to_string()).unwrap();
    entry.audio_path = Some(audio_name.to_string());
    entry.status = EntryStatus::Ready;
    storage.update_entry(entry.clone()).unwrap();
    let path = storage.data_dir().join("audio").join(audio_name);
    std::fs::write(path, contents).unwrap();
    entry.id
}

#[test]
fn export_audio_to_copies_bytes_and_keeps_cache_intact() {
    let (storage, _dir) = make_service();
    let contents = b"ogg opus payload";
    let id = seed_audio_entry(&storage, "audio.opus", contents);
    let target_dir = TempDir::new().unwrap();
    let target = target_dir.path().join("export.opus");

    super::export::export_audio_to(&storage, &id.to_string(), &target).unwrap();

    assert_eq!(std::fs::read(&target).unwrap(), contents);
    // The cached original must stay in place.
    assert!(storage.data_dir().join("audio").join("audio.opus").exists());
}

#[test]
fn export_audio_to_fails_with_no_audio_when_entry_has_no_file() {
    let (storage, _dir) = make_service();
    let entry = storage.add_entry("текст".to_string()).unwrap();

    let err = super::export::export_audio_to(
        &storage,
        &entry.id.to_string(),
        Path::new("/tmp/ruvox-export-should-not-exist.opus"),
    )
    .unwrap_err();

    assert_not_found(err, "export.no_audio");
}

#[test]
fn export_audio_to_fails_with_no_audio_when_cache_file_was_evicted() {
    let (storage, _dir) = make_service();
    let id = seed_audio_entry(&storage, "audio.opus", b"payload");
    // Evict the cached file: the entry still references it.
    std::fs::remove_file(storage.data_dir().join("audio").join("audio.opus")).unwrap();
    let target_dir = TempDir::new().unwrap();

    let err = super::export::export_audio_to(
        &storage,
        &id.to_string(),
        &target_dir.path().join("export.opus"),
    )
    .unwrap_err();

    assert_not_found(err, "export.no_audio");
}

#[test]
fn export_audio_to_fails_with_not_found_for_missing_entry() {
    let (storage, _dir) = make_service();
    let target_dir = TempDir::new().unwrap();

    let err = super::export::export_audio_to(
        &storage,
        &uuid::Uuid::new_v4().to_string(),
        &target_dir.path().join("export.opus"),
    )
    .unwrap_err();

    assert_not_found(err, "entry.not_found");
}

#[test]
fn export_audio_to_maps_target_io_failure_to_copy_failed() {
    let (storage, _dir) = make_service();
    let contents = b"ogg opus payload";
    let id = seed_audio_entry(&storage, "audio.opus", contents);
    // Target parent directory does not exist — the copy fails at the OS
    // level (the save dialog guarantees an existing parent in real use;
    // this pins the error mapping).
    let target_dir = TempDir::new().unwrap();
    let target = target_dir.path().join("missing-dir").join("export.opus");

    let err = super::export::export_audio_to(&storage, &id.to_string(), &target).unwrap_err();

    match err {
        CommandError::Internal { code, .. } => assert_eq!(code, "export.copy_failed"),
        other => panic!("expected Internal, got {other:?}"),
    }
}

/// A real Opus file exported to a `.wav` target is decoded to PCM WAV,
/// and the cached original stays untouched (#252).
#[test]
fn export_audio_to_wav_target_converts_opus_audio() {
    let (storage, _dir) = make_service();
    let (id, _src_dir) = seed_opus_entry_from_sine(&storage);

    let target_dir = TempDir::new().unwrap();
    let target = target_dir.path().join("export.wav");

    super::export::export_audio_to(&storage, &id.to_string(), &target).unwrap();

    let reader = hound::WavReader::open(&target).unwrap();
    let spec = reader.spec();
    assert_eq!(spec.channels, 1);
    assert_eq!(spec.sample_rate, 48_000);
    assert_eq!(spec.sample_format, hound::SampleFormat::Int);
    assert!(
        reader.duration() > 44_000,
        "expected ~1 s of audio, got {}",
        reader.duration()
    );
    assert!(
        storage
            .data_dir()
            .join("audio")
            .join(format!("{id}.opus"))
            .exists(),
        "cached opus original must stay in place"
    );
}

/// A corrupt `.opus` exported to a `.wav` target fails with the
/// conversion error, not the copy error (#252).
#[test]
fn export_audio_to_wav_target_maps_decode_failure_to_convert_failed() {
    let (storage, _dir) = make_service();
    let id = seed_audio_entry(&storage, "audio.opus", b"corrupt payload");
    let target_dir = TempDir::new().unwrap();
    let target = target_dir.path().join("export.wav");

    let err = super::export::export_audio_to(&storage, &id.to_string(), &target).unwrap_err();

    match err {
        CommandError::Internal { code, .. } => assert_eq!(code, "export.convert_failed"),
        other => panic!("expected Internal, got {other:?}"),
    }
    assert!(!target.exists(), "no target file must be left behind");
}

/// A failure before the decoder writes anything (corrupt source) must
/// not delete a file the user already had at the target path — the save
/// dialog confirmed overwriting it, but this export never started (#252
/// review follow-up).
#[test]
fn export_audio_to_wav_failure_keeps_preexisting_target() {
    let (storage, _dir) = make_service();
    let id = seed_audio_entry(&storage, "audio.opus", b"corrupt payload");
    let target_dir = TempDir::new().unwrap();
    let target = target_dir.path().join("export.wav");
    std::fs::write(&target, b"user's previous export").unwrap();

    let err = super::export::export_audio_to(&storage, &id.to_string(), &target).unwrap_err();

    match err {
        CommandError::Internal { code, .. } => assert_eq!(code, "export.convert_failed"),
        other => panic!("expected Internal, got {other:?}"),
    }
    assert_eq!(
        std::fs::read(&target).unwrap(),
        b"user's previous export",
        "the pre-existing target file must survive a failed conversion"
    );
}

/// The extension dispatch is case-insensitive: an `export.WAV` target
/// converts just like a lowercase one.
#[test]
fn export_audio_to_uppercase_wav_target_converts() {
    let (storage, _dir) = make_service();
    let (id, _wav_dir) = seed_opus_entry_from_sine(&storage);

    let target_dir = TempDir::new().unwrap();
    let target = target_dir.path().join("export.WAV");

    super::export::export_audio_to(&storage, &id.to_string(), &target).unwrap();

    let reader = hound::WavReader::open(&target).unwrap();
    assert_eq!(reader.spec().sample_rate, 48_000);
}

/// A target without a recognizable extension is a byte-for-byte copy
/// (spec: "every other combination") — the source bytes must arrive
/// verbatim.
#[test]
fn export_audio_to_extensionless_target_copies_bytes() {
    let (storage, _dir) = make_service();
    let contents = b"ogg opus payload";
    let id = seed_audio_entry(&storage, "audio.opus", contents);
    let target_dir = TempDir::new().unwrap();
    let target = target_dir.path().join("exported-audio");

    super::export::export_audio_to(&storage, &id.to_string(), &target).unwrap();

    assert_eq!(std::fs::read(&target).unwrap(), contents);
}

/// Seed a ready entry whose cached audio is a real Opus file (a sine
/// WAV encoded through `encode_wav_to_opus`), so conversion tests
/// exercise an actually decodable stream.
fn seed_opus_entry_from_sine(storage: &StorageService) -> (EntryId, TempDir) {
    let id = storage.add_entry("текст".to_string()).unwrap().id;
    let dir = TempDir::new().unwrap();
    let wav_path = dir.path().join("src.wav");
    crate::storage::test_util::write_sine_wav(&wav_path, 24_000, 440.0, 0.25);
    crate::audio::encode_wav_to_opus(
        &wav_path,
        &storage.data_dir().join("audio").join(format!("{id}.opus")),
    )
    .unwrap();
    let mut entry = storage.get_entry(&id).unwrap();
    entry.audio_path = Some(format!("{id}.opus"));
    entry.status = EntryStatus::Ready;
    storage.update_entry(entry).unwrap();
    (id, dir)
}

// ── preview_pronunciation ────────────────────────────────────────────────────

/// The dictionary editor's preview speaks the pipeline reading of one word
/// and returns it with a playable WAV — and leaves no trace in the history,
/// the queue or the synthesis-event stream (issue #349).
#[tokio::test]
async fn preview_pronunciation_normalize_speaks_the_current_reading() {
    use crate::test_support::{build_test_app, record_events};

    let t = build_test_app();
    let events = record_events(
        &t.app,
        &[
            "entry_updated",
            "tts_error",
            "tts_fatal",
            "model_loading",
            "model_loaded",
        ],
    );

    let result = preview_pronunciation(t.state(), "IPv6".to_string(), "normalize".to_string())
        .await
        .unwrap();

    // The pipeline reading, not the raw token.
    assert_eq!(result.spoken_text, "ай пи ви шесть");
    assert!(result.duration_sec > 0.0);
    let wav = base64::engine::general_purpose::STANDARD
        .decode(&result.wav_base64)
        .expect("wav_base64 is valid base64");
    assert_eq!(&wav[..4], b"RIFF", "preview must return a WAV file");

    // No entry, no queue marker, no synthesis event.
    assert!(t.state().storage.get_all_entries().is_empty());
    assert!(t.state().synthesize_entered.lock().is_empty());
    assert!(events.lock().unwrap().is_empty());

    // The ephemeral WAV is gone; only the (empty) preview directory remains.
    let preview_dir = t.state().preview_dir.clone();
    assert_eq!(std::fs::read_dir(&preview_dir).unwrap().count(), 0);
}

/// The spoken-form preview keeps the `+` mark exactly when the active
/// engine's profile renders stress (Silero Native: `Stress::Auto`).
#[tokio::test]
async fn preview_pronunciation_spoken_keeps_the_mark_for_a_stress_engine() {
    use crate::test_support::build_test_app_with_kind;

    let t = build_test_app_with_kind(EngineKind::SileroNative);
    assert_ne!(t.state().tts.text_profile().stress, Stress::None);

    let result = preview_pronunciation(
        t.state(),
        "айпи ви ш+есть".to_string(),
        "spoken".to_string(),
    )
    .await
    .unwrap();

    assert_eq!(result.spoken_text, "айпи ви ш+есть");
}

/// A malformed mark is a typed rejection, not a silent strip.
#[tokio::test]
async fn preview_pronunciation_rejects_a_malformed_mark() {
    use crate::test_support::build_test_app;

    let t = build_test_app();
    let err = preview_pronunciation(t.state(), "Моск+ва".to_string(), "spoken".to_string())
        .await
        .unwrap_err();

    match err {
        CommandError::Internal { code, .. } => assert_eq!(code, "preview.invalid_stress"),
        other => panic!("expected preview.invalid_stress, got {other:?}"),
    }
}

/// Nothing to speak is a typed rejection (the frontend disables the control,
/// the backend still refuses instead of asking the engine for silence).
#[tokio::test]
async fn preview_pronunciation_rejects_empty_text() {
    use crate::test_support::build_test_app;

    let t = build_test_app();
    let err = preview_pronunciation(t.state(), "   ".to_string(), "spoken".to_string())
        .await
        .unwrap_err();

    match err {
        CommandError::Internal { code, .. } => assert_eq!(code, "preview.empty_text"),
        other => panic!("expected preview.empty_text, got {other:?}"),
    }
}

/// An unknown mode is a typed rejection.
#[tokio::test]
async fn preview_pronunciation_rejects_an_unknown_mode() {
    use crate::test_support::build_test_app;

    let t = build_test_app();
    let err = preview_pronunciation(t.state(), "IPv6".to_string(), "shout".to_string())
        .await
        .unwrap_err();

    match err {
        CommandError::Internal { code, params, .. } => {
            assert_eq!(code, "preview.invalid_mode");
            assert_eq!(params, vec!["shout".to_string()]);
        }
        other => panic!("expected preview.invalid_mode, got {other:?}"),
    }
}

/// A queue entry inside `tts.synthesize` owns the engine: the preview refuses
/// instead of queueing behind a narration or sharing its cancel flag. The
/// marker is held together with `preview_lock` because that is the state
/// [`synthesize_audio`] establishes (see
/// `synthesize_audio_marks_and_locks_the_engine_around_the_tts_call`).
#[tokio::test]
async fn preview_pronunciation_refuses_while_the_queue_synthesizes() {
    use crate::test_support::build_test_app;

    let t = build_test_app();
    let state = t.state();
    let _queue_owns_the_engine = state.preview_lock.lock().await;
    state.synthesize_entered.lock().insert(uuid::Uuid::new_v4());

    let err = preview_pronunciation(t.state(), "IPv6".to_string(), "normalize".to_string())
        .await
        .unwrap_err();

    match err {
        CommandError::Internal { code, .. } => assert_eq!(code, "preview.engine_busy"),
        other => panic!("expected preview.engine_busy, got {other:?}"),
    }
    // The engine was never reached, so no preview file was staged.
    let preview_dir = t.state().preview_dir.clone();
    assert!(!preview_dir.exists() || std::fs::read_dir(&preview_dir).unwrap().count() == 0);
}

/// The queue's half of the serialization: `synthesize_audio` takes
/// `preview_lock` for the whole engine call and sets the "inside TTS" marker
/// inside it, so a preview can never slip between the check and the call.
#[tokio::test]
async fn synthesize_audio_marks_and_locks_the_engine_around_the_tts_call() {
    use crate::test_support::StubEngine;

    let (storage, _dir) = make_service();
    let engine = Arc::new(StubEngine::new());
    engine.block_synthesis();
    let engine_for_task = Arc::clone(&engine);
    let (_emitter, _log) = recording_emitter();
    let _voices_dir = TempDir::new().unwrap();
    let entered = Arc::new(Mutex::new(HashSet::new()));
    let entered_for_task = Arc::clone(&entered);
    let preview_lock = Arc::new(tokio::sync::Mutex::new(()));
    let lock_for_task = Arc::clone(&preview_lock);
    let entry_id = uuid::Uuid::new_v4();

    let task = tokio::spawn(async move {
        synthesize_audio(
            engine_for_task.as_ref(),
            &storage,
            &entered_for_task,
            &lock_for_task,
            &entry_id,
            "текст".to_string(),
            Vec::new(),
            &empty_mapping(),
            ProgressSink::silent(),
        )
        .await
    });

    // The stub parks inside `synthesize`; wait until the marker is visible,
    // which (by construction) can only happen while the lock is held.
    let mut waited = 0;
    while entered.lock().is_empty() {
        assert!(
            waited < 200,
            "synthesize_audio never entered the engine stage"
        );
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        waited += 1;
    }
    assert!(
        preview_lock.try_lock().is_err(),
        "the engine call must hold preview_lock"
    );

    engine.release_synthesis();
    let outcome = task.await.unwrap().unwrap();
    assert!(outcome.out_wav_path.exists());
    assert!(preview_lock.try_lock().is_ok(), "the lock must be released");
    assert!(entered.lock().is_empty(), "the marker must be cleared");
}

/// The other direction: while a preview synthesizes, the queue waits for the
/// engine instead of failing, and completes as soon as the preview releases
/// it. The marker stays empty while waiting — nothing for `cancel_synthesis`
/// to kill.
#[tokio::test]
async fn synthesize_audio_waits_for_a_preview_and_then_completes() {
    use crate::test_support::StubEngine;

    let (storage, _dir) = make_service();
    let engine = Arc::new(StubEngine::new());
    let (_emitter, _log) = recording_emitter();
    let _voices_dir = TempDir::new().unwrap();
    let entered = Arc::new(Mutex::new(HashSet::new()));
    let entered_for_task = Arc::clone(&entered);
    let preview_lock = Arc::new(tokio::sync::Mutex::new(()));

    // "A preview is synthesizing": it owns the engine for a short while.
    let preview = preview_lock.lock().await;

    let lock_for_task = Arc::clone(&preview_lock);
    let mut task = tokio::spawn(async move {
        synthesize_audio(
            engine.as_ref(),
            &storage,
            &entered_for_task,
            &lock_for_task,
            &uuid::Uuid::new_v4(),
            "текст".to_string(),
            Vec::new(),
            &empty_mapping(),
            ProgressSink::silent(),
        )
        .await
    });
    // Let the task reach the lock before probing it.
    tokio::task::yield_now().await;
    tokio::task::yield_now().await;

    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(50), &mut task)
            .await
            .is_err(),
        "the queue must wait for the preview to release the engine"
    );
    assert!(
        entered.lock().is_empty(),
        "the entry must not be marked while the queue waits"
    );

    drop(preview);
    let outcome = task.await.unwrap().unwrap();
    assert!(outcome.out_wav_path.exists());
    assert!(entered.lock().is_empty());
}

/// An engine failure keeps the engine's site id on the wire (the form says
/// "model not installed" instead of a generic sentence) and leaves no trace:
/// no history entry, no leaked preview WAV.
#[tokio::test]
async fn preview_pronunciation_surfaces_the_engine_site_code() {
    use crate::test_support::build_test_app;

    let t = build_test_app();
    t.engine.fail_with("model is not downloaded");

    let err = preview_pronunciation(t.state(), "IPv6".to_string(), "normalize".to_string())
        .await
        .unwrap_err();

    match err {
        CommandError::SynthesisError { code, message, .. } => {
            assert_eq!(code, "stub_failure");
            assert_eq!(message.as_deref(), Some("model is not downloaded"));
        }
        other => panic!("expected the engine site code, got {other:?}"),
    }
    assert!(t.state().storage.get_all_entries().is_empty());
    let preview_dir = t.state().preview_dir.clone();
    assert!(!preview_dir.exists() || std::fs::read_dir(&preview_dir).unwrap().count() == 0);
}

/// TeraTTS declares `Stress::Manual`: the `+` is the only stress it renders,
/// so the spoken preview keeps it (the `Stress::Auto` case above is a
/// different path in the engine adapters).
#[tokio::test]
async fn preview_pronunciation_spoken_keeps_the_mark_for_a_manual_stress_engine() {
    use crate::test_support::build_test_app_with_kind;

    let t = build_test_app_with_kind(EngineKind::TeraTts);
    assert_eq!(t.state().tts.text_profile().stress, Stress::Manual);

    let result = preview_pronunciation(
        t.state(),
        "айпи ви ш+есть".to_string(),
        "spoken".to_string(),
    )
    .await
    .unwrap();

    assert_eq!(result.spoken_text, "айпи ви ш+есть");
}

/// The preview accepts one word or one spoken form; a pasted paragraph is a
/// typed rejection carrying both lengths, not a multi-second engine run.
#[tokio::test]
async fn preview_pronunciation_rejects_text_over_the_limit() {
    use crate::test_support::build_test_app;

    let t = build_test_app();
    let text = "а".repeat(super::PREVIEW_MAX_CHARS + 1);
    let err = preview_pronunciation(t.state(), text, "normalize".to_string())
        .await
        .unwrap_err();

    match err {
        CommandError::Internal { code, params, .. } => {
            assert_eq!(code, "preview.text_too_long");
            assert_eq!(
                params,
                vec![
                    (super::PREVIEW_MAX_CHARS + 1).to_string(),
                    super::PREVIEW_MAX_CHARS.to_string(),
                ]
            );
        }
        other => panic!("expected preview.text_too_long, got {other:?}"),
    }
}

/// `preview_play` decodes the WAV the dialog cached and hands the bytes to the
/// preview player, which owns the mpv instance and the temporary file.
#[tokio::test]
async fn preview_play_hands_the_wav_to_the_preview_player() {
    use crate::test_support::build_test_app;

    let t = build_test_app();
    let wav = b"RIFF....WAVEfmt ".to_vec();
    let encoded = base64::engine::general_purpose::STANDARD.encode(&wav);

    preview_play(t.state(), encoded).await.unwrap();

    assert_eq!(t.preview_audio.played(), vec![wav]);
}

/// A payload that is not base64 is a typed rejection: nothing is handed to
/// the player, and the dialog shows its inline play-failed line.
#[tokio::test]
async fn preview_play_rejects_malformed_base64() {
    use crate::test_support::build_test_app;

    let t = build_test_app();
    let err = preview_play(t.state(), "not base64!!".to_string())
        .await
        .unwrap_err();

    match err {
        CommandError::Internal { code, .. } => assert_eq!(code, "preview.invalid_audio"),
        other => panic!("expected preview.invalid_audio, got {other:?}"),
    }
    assert!(t.preview_audio.played().is_empty());
}

/// The command is reachable directly, so a modified client must not be able to
/// make the backend write and play an arbitrarily large file.
#[tokio::test]
async fn preview_play_rejects_oversized_audio() {
    use crate::test_support::build_test_app;

    let t = build_test_app();
    let oversized = "A".repeat(super::PREVIEW_MAX_WAV_BYTES / 3 * 4 + 8);
    let err = preview_play(t.state(), oversized).await.unwrap_err();

    match err {
        CommandError::Internal { code, .. } => assert_eq!(code, "preview.audio_too_large"),
        other => panic!("expected preview.audio_too_large, got {other:?}"),
    }
    assert!(t.preview_audio.played().is_empty());
}

/// `preview_stop` is idempotent and always reaches the player: the editor
/// calls it on every close, including when nothing was playing.
#[tokio::test]
async fn preview_stop_stops_the_preview_player() {
    use crate::test_support::build_test_app;

    let t = build_test_app();
    preview_stop(t.state()).await.unwrap();

    assert_eq!(t.preview_audio.stop_count(), 1);
}

/// A player failure (missing mpv, no audio device) is a typed command error,
/// not a panic and not a silent no-op.
#[tokio::test]
async fn preview_play_maps_a_player_failure() {
    use crate::test_support::build_test_app;

    let t = build_test_app();
    t.preview_audio.fail_next_play();
    let encoded = base64::engine::general_purpose::STANDARD.encode(b"RIFF");

    let err = preview_play(t.state(), encoded).await.unwrap_err();

    match err {
        CommandError::Internal { code, .. } => assert_eq!(code, "preview.play_failed"),
        other => panic!("expected preview.play_failed, got {other:?}"),
    }
}

/// The startup sweep removes only leftovers older than the window: a WAV of a
/// run in flight (or one another window just wrote) must survive. A missing
/// directory means no preview has ever run and is not an error.
#[test]
fn sweep_stale_previews_removes_only_old_files() {
    let dir = TempDir::new().unwrap();
    let old = dir.path().join("old.wav");
    let fresh = dir.path().join("fresh.wav");
    std::fs::write(&old, b"RIFF").unwrap();
    std::fs::write(&fresh, b"RIFF").unwrap();

    let hour_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(60 * 60);
    std::fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(hour_ago)
        .unwrap();

    let cutoff = std::time::SystemTime::now() - super::PREVIEW_STALE_AFTER;
    let removed = super::sweep_stale_previews(dir.path(), cutoff).unwrap();

    assert_eq!(removed, 1);
    assert!(!old.exists());
    assert!(fresh.exists());
    assert_eq!(
        super::sweep_stale_previews(&dir.path().join("absent"), cutoff).unwrap(),
        0
    );
}

fn local_bundle_channel() -> &'static str {
    static CHANNEL: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CHANNEL.get_or_init(|| {
        use sha2::Digest;
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let asset = b"small model payload";
        let manifest = serde_json::json!({
            "format_version": 1,
            "bundle_version": 1,
            "model_id": "test",
            "model_version": "1",
            "upstream_repo": "test/repo",
            "upstream_revision": "abc",
            "opset": 19,
            "sample_rate": 44_100,
            "created_at_utc": "2026-01-01T00:00:00Z",
            "voices": [{ "id": "ru_m5", "language": "ru" }],
            "files": [{
                "path": "models/a.bin",
                "asset": "models__a.bin",
                "size": asset.len(),
                "sha256": format!("{:x}", sha2::Sha256::digest(asset)),
            }],
        })
        .to_string()
        .into_bytes();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let channel = serde_json::json!({
            "format_version": 1,
            "asset": "teratts",
            "bundle_version": "1",
            "manifest_url": format!("{base}/manifest.json"),
            "manifest_sha256": crate::tts::model_lifecycle::sha256_bytes(&manifest),
            "size_bytes": manifest.len(),
        })
        .to_string()
        .into_bytes();

        let server = std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    return;
                };
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..n]);
                let path = request.split_whitespace().nth(1).unwrap_or("/");
                let body: &[u8] = match path {
                    "/channels/teratts.json" => &channel,
                    "/manifest.json" => &manifest,
                    "/models__a.bin" => asset,
                    _ => b"not found",
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(body);
            }
        });
        std::mem::forget(server);
        base
    })
}

fn assert_bundle_installed(t: &crate::test_support::TestApp) {
    assert!(t.bundle_dir().join("manifest.json").is_file());
    assert_eq!(
        std::fs::read(t.bundle_dir().join("models/a.bin")).unwrap(),
        b"small model payload"
    );
}

#[tokio::test]
async fn active_engine_can_download_its_missing_bundle() {
    use crate::test_support::build_test_app_with_kind;

    let base = local_bundle_channel();
    // SAFETY: both tests in this module set the same value; no other test here
    // resolves a channel URL concurrently.
    unsafe {
        std::env::set_var("RUVOX_MODEL_CHANNEL_BASE", format!("{base}/channels"));
    }
    let t = build_test_app_with_kind(EngineKind::TeraTts);
    let result = super::download_teratts_bundle(t.state()).await;
    unsafe { std::env::remove_var("RUVOX_MODEL_CHANNEL_BASE") };

    result.expect("first-run install of the active engine's missing bundle succeeds");
    assert_bundle_installed(&t);
}

#[tokio::test]
async fn active_engine_can_install_its_missing_bundle_from_the_inventory() {
    use crate::test_support::build_test_app_with_kind;

    let base = local_bundle_channel();
    // SAFETY: both tests in this module set the same value; no other test here
    // resolves a channel URL concurrently.
    unsafe {
        std::env::set_var("RUVOX_MODEL_CHANNEL_BASE", format!("{base}/channels"));
    }
    let t = build_test_app_with_kind(EngineKind::TeraTts);
    let result = super::install_model_asset(t.state(), "teratts".to_string()).await;
    unsafe { std::env::remove_var("RUVOX_MODEL_CHANNEL_BASE") };

    result.expect("inventory install of the active engine's missing bundle succeeds");
    assert_bundle_installed(&t);
}
