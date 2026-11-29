import type { TextEntry } from '../lib/tauri';

/** Baseline TextEntry for component tests; override only fields a test cares about. */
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
    title: null,
    note: null,
    created_at: '2026-07-27T00:00:00Z',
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
