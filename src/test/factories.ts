import type { GenerationParams, TextEntry } from '../lib/tauri';

/** Baseline TextEntry for component tests; override only fields a test cares about.
 * Timestamps follow the storage contract: naive UTC, without a `Z` suffix. */
export function makeTextEntry(overrides: Partial<TextEntry> = {}): TextEntry {
  return {
    id: 'entry-1',
    original_text: 'тестовый текст',
    normalized_text: null,
    status: 'ready',
    format: 'plain',
    display_mode: null,
    html_source: null,
    source: null,
    source_path: null,
    asset_mode: null,
    asset_dir: null,
    asset_fallback_count: 0,
    title: null,
    note: null,
    important: false,
    created_at: '2026-07-27T00:00:00',
    audio_generated_at: null,
    audio_path: null,
    timestamps_path: null,
    duration_sec: null,
    was_regenerated: false,
    generation_count: 0,
    generation: null,
    error_message: null,
    ...overrides,
  };
}

/** Baseline GenerationParams for component tests; override the differing fields. */
export function makeGenerationParams(
  overrides: Partial<GenerationParams> = {},
): GenerationParams {
  return {
    engine: 'silero_native',
    voice: 'xenia',
    sample_rate: 24000,
    model: null,
    app_version: '0.5.0',
    code_block_mode: null,
    image_mode: null,
    normalized_text_sha256: null,
    audio_codec: 'Ogg Opus',
    audio_bytes: null,
    ...overrides,
  };
}
