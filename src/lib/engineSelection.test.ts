import { afterEach, describe, expect, it, vi } from 'vitest';

import {
  applyEngineChange,
  buildSettingsPatch,
  computeEngineFormState,
  voiceForEngine,
  type AvailabilityMap,
} from './engineSelection';
import type { EngineKind, LegacyEngineId } from './tauri';

const off = (code: string) => ({
  available: false,
  reason: { code },
  reads_latin_natively: false,
});
const on = (reads_latin_natively = false) => ({
  available: true,
  reason: null,
  reads_latin_natively,
});

/** Config slice used by the form-state tests; voice fields stay fixed so the
 * cases are about engine selection, not about voice round-tripping. */
function cfg(
  engine: LegacyEngineId,
  overrides: Partial<{
    speaker: string;
    teratts_voice: string;
    gigaedge_voice: string;
  }> = {},
) {
  return {
    engine,
    speaker: overrides.speaker ?? 'xenia',
    teratts_voice: overrides.teratts_voice ?? 'ru_f1',
    gigaedge_voice: overrides.gigaedge_voice ?? 'voice_1',
  };
}

function availability(overrides: Partial<AvailabilityMap> = {}): AvailabilityMap {
  return {
    silero: off('silero.uv_missing'),
    silero_native: off('native.bundle_missing'),
    teratts: off('teratts.bundle_missing'),
    gigaedge: off('gigaedge.bundle_missing'),
    ...overrides,
  };
}

afterEach(() => vi.unstubAllEnvs());

describe('voiceForEngine', () => {
  // Mirrors `voice_for_engine` in src-tauri/src/commands/synthesis.rs: the
  // dictionary preview keys its cache on this value, so a wrong engine → voice
  // mapping would serve stale audio after an engine switch.
  const config = {
    speaker: 'xenia',
    teratts_voice: 'ru_f1',
    gigaedge_voice: 'voice_1',
  };

  it('uses the TeraTTS voice for teratts', () => {
    expect(voiceForEngine('teratts', config)).toBe('ru_f1');
  });

  it('uses the GigaEdge voice for gigaedge', () => {
    expect(voiceForEngine('gigaedge', config)).toBe('voice_1');
  });

  it('uses the speaker for both Silero engines', () => {
    expect(voiceForEngine('silero', config)).toBe('xenia');
    expect(voiceForEngine('silero_native', config)).toBe('xenia');
  });

  it('falls back to the per-engine defaults when a voice is unset', () => {
    const empty = { speaker: '', teratts_voice: '', gigaedge_voice: '' };
    expect(voiceForEngine('teratts', empty)).toBe('ru_m5');
    expect(voiceForEngine('silero', empty)).toBe('aidar');
    expect(voiceForEngine('silero_native', empty)).toBe('aidar');
    expect(voiceForEngine('gigaedge', empty)).toBe('voice_2');
  });
});

describe('computeEngineFormState fallback order', () => {
  it('picks the first available engine in release order', () => {
    vi.stubEnv('DEV', false);
    const available: EngineKind[] = ['teratts', 'gigaedge', 'silero_native'];
    for (const first of available) {
      const map = availability({ [first]: on() });
      const s = computeEngineFormState(cfg('piper'), map);
      expect(s.engine, `first available for ${first}`).toBe(first);
      expect(s.coercedAwayFromUnavailable).toBe(true);
    }
    // Earlier in the order wins when several bundles are present.
    expect(computeEngineFormState(cfg('piper'), availability({
      teratts: on(true),
      gigaedge: on(),
      silero_native: on(),
    })).engine).toBe('teratts');
  });

  it('never selects ttsd Silero in a release build', () => {
    vi.stubEnv('DEV', false);
    const s = computeEngineFormState(cfg('piper'), availability({ silero: on() }));
    expect(s.engine).toBe('teratts');
    expect(s.coercedAwayFromUnavailable).toBe(true);
  });

  it('appends ttsd Silero only in the Vite dev server, after the bundles', () => {
    vi.stubEnv('DEV', true);
    expect(computeEngineFormState(cfg('piper'), availability({ silero: on() })).engine).toBe(
      'silero',
    );
    const s = computeEngineFormState(cfg('piper'), availability({ silero: on(), gigaedge: on() }));
    expect(s.engine).toBe('gigaedge');
  });

  it('coerces a legacy piper id even when a selectable engine is available', () => {
    vi.stubEnv('DEV', false);
    const s = computeEngineFormState(cfg('piper'), availability({ teratts: on(true) }));
    expect(s.engine).toBe('teratts');
    expect(s.coercedAwayFromUnavailable).toBe(true);
    expect(s.terattsVoice).toBe('ru_f1');
  });

  it('preserves a saved engine when it is available', () => {
    vi.stubEnv('DEV', false);
    const s = computeEngineFormState(
      cfg('silero_native', { speaker: 'baya' }),
      availability({ silero_native: on() }),
    );
    expect(s.engine).toBe('silero_native');
    expect(s.sileroSpeaker).toBe('baya');
    expect(s.coercedAwayFromUnavailable).toBe(false);
  });

  it('does not flag coercion when the fallback equals the saved engine', () => {
    vi.stubEnv('DEV', false);
    const s = computeEngineFormState(cfg('teratts'), availability());
    expect(s.engine).toBe('teratts');
    expect(s.coercedAwayFromUnavailable).toBe(false);
  });

  it('coerces a saved engine away when its bundle is missing', () => {
    vi.stubEnv('DEV', false);
    const s = computeEngineFormState(
      cfg('silero_native', { speaker: 'random' }),
      availability({ gigaedge: on() }),
    );
    expect(s.engine).toBe('gigaedge');
    expect(s.sileroSpeaker).toBe('random');
    expect(s.coercedAwayFromUnavailable).toBe(true);
  });

  it('uses default voices when the saved fields are empty and coerces random for native', () => {
    vi.stubEnv('DEV', false);
    const s = computeEngineFormState(
      cfg('silero_native', { speaker: 'random', teratts_voice: '', gigaedge_voice: '' }),
      availability({ silero_native: on() }),
    );
    expect(s.sileroSpeaker).toBe('aidar');
    expect(s.terattsVoice).toBe('ru_m5');
    expect(s.gigaEdgeVoice).toBe('voice_2');
  });
});

describe('applyEngineChange', () => {
  const all = availability({
    silero: on(),
    silero_native: on(),
    teratts: on(true),
    gigaedge: on(),
  });
  const start = computeEngineFormState(cfg('teratts'), all);

  it('flips to the selected engine and clears the coercion alert', () => {
    const next = applyEngineChange(start, 'gigaedge', all);
    expect(next.engine).toBe('gigaedge');
    expect(next.gigaEdgeVoice).toBe('voice_1');
    expect(next.coercedAwayFromUnavailable).toBe(false);
  });

  it('rejects a flip to an unavailable engine', () => {
    const next = applyEngineChange(start, 'silero_native', availability());
    expect(next).toEqual(start);
  });

  it('coerces the random speaker away when switching to silero_native', () => {
    const withRandom = { ...start, sileroSpeaker: 'random' };
    expect(applyEngineChange(withRandom, 'silero_native', all).sileroSpeaker).toBe('aidar');
    expect(applyEngineChange(withRandom, 'silero', all).sileroSpeaker).toBe('random');
  });
});

describe('buildSettingsPatch', () => {
  const values = {
    engine: 'teratts' as const,
    speaker: 'aidar',
    sample_rate: 24000,
    theme: 'dark' as const,
  };

  it('includes the engine on a normal save', () => {
    const patch = buildSettingsPatch(values, false);
    expect(patch.engine).toBe('teratts');
    expect(patch.speaker).toBe('aidar');
  });

  it('omits the engine while the form is coerced away from an unavailable one', () => {
    // Persisting a coerced fallback would overwrite the saved engine (or the
    // teratts default on a bundle-less fresh install) before a download.
    const patch = buildSettingsPatch(values, true);
    expect('engine' in patch).toBe(false);
    expect(patch.theme).toBe('dark');
  });
});
