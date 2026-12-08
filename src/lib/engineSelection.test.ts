import { describe, expect, it } from 'vitest';

import {
  applyEngineChange,
  buildSettingsPatch,
  computeEngineFormState,
  voiceForEngine,
  type AvailabilityMap,
} from './engineSelection';

/// Config slice used by the form-state tests; `teratts_voice` is required by
/// the reducer, so one helper keeps the cases about the engine, not the field.
function cfg(
  engine: 'piper' | 'silero' | 'silero_native' | 'teratts' | 'gigaedge',
  piper_voice: string,
  speaker: string,
) {
  return {
    engine,
    piper_voice,
    speaker,
    teratts_voice: 'ru_m5',
    gigaedge_voice: 'voice_2',
  };
}

const BOTH_AVAILABLE: AvailabilityMap = {
  piper: { available: true, reason: null, reads_latin_natively: false },
  silero: { available: true, reason: null, reads_latin_natively: false },
  silero_native: { available: false, reason: { code: 'native.bundle_missing' }, reads_latin_natively: false },
  teratts: { available: false, reason: { code: 'teratts.bundle_missing' }, reads_latin_natively: true },
  gigaedge: {
    available: false,
    reason: { code: 'gigaedge.bundle_missing' },
    reads_latin_natively: false,
  },
};

const ALL_AVAILABLE: AvailabilityMap = {
  piper: { available: true, reason: null, reads_latin_natively: false },
  silero: { available: true, reason: null, reads_latin_natively: false },
  silero_native: { available: true, reason: null, reads_latin_natively: false },
  teratts: { available: true, reason: null, reads_latin_natively: true },
  gigaedge: { available: true, reason: null, reads_latin_natively: false },
};

const ONLY_PIPER: AvailabilityMap = {
  piper: { available: true, reason: null, reads_latin_natively: false },
  silero: { available: false, reason: { code: 'silero.uv_missing' }, reads_latin_natively: false },
  silero_native: { available: false, reason: { code: 'native.bundle_missing' }, reads_latin_natively: false },
  teratts: { available: false, reason: { code: 'teratts.bundle_missing' }, reads_latin_natively: true },
  gigaedge: {
    available: false,
    reason: { code: 'gigaedge.bundle_missing' },
    reads_latin_natively: false,
  },
};

const ONLY_SILERO: AvailabilityMap = {
  piper: { available: false, reason: { code: 'test.voice_missing' }, reads_latin_natively: false },
  silero: { available: true, reason: null, reads_latin_natively: false },
  silero_native: { available: false, reason: { code: 'native.bundle_missing' }, reads_latin_natively: false },
  teratts: { available: false, reason: { code: 'teratts.bundle_missing' }, reads_latin_natively: true },
  gigaedge: {
    available: false,
    reason: { code: 'gigaedge.bundle_missing' },
    reads_latin_natively: false,
  },
};

const NEITHER: AvailabilityMap = {
  piper: { available: false, reason: { code: 'test.oops' }, reads_latin_natively: false },
  silero: { available: false, reason: { code: 'test.oops' }, reads_latin_natively: false },
  silero_native: { available: false, reason: { code: 'test.oops' }, reads_latin_natively: false },
  teratts: { available: false, reason: { code: 'test.oops' }, reads_latin_natively: true },
  gigaedge: {
    available: false,
    reason: { code: 'gigaedge.bundle_missing' },
    reads_latin_natively: false,
  },
};
describe('voiceForEngine', () => {
  // Mirrors `voice_for_engine` in src-tauri/src/commands/synthesis.rs: the
  // dictionary preview keys its cache on this value, so a wrong engine → voice
  // mapping would serve stale audio after an engine switch.
  const config = {
    piper_voice: 'ruslan',
    speaker: 'xenia',
    teratts_voice: 'ru_f1',
    gigaedge_voice: 'voice_1',
  };

  it('uses the Piper voice for piper', () => {
    expect(voiceForEngine('piper', config)).toBe('ruslan');
  });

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
    const empty = {
      piper_voice: '',
      speaker: '',
      teratts_voice: '',
      gigaedge_voice: '',
    };
    expect(voiceForEngine('piper', empty)).toBe('ruslan');
    expect(voiceForEngine('teratts', empty)).toBe('ru_m5');
    expect(voiceForEngine('silero', empty)).toBe('aidar');
    expect(voiceForEngine('silero_native', empty)).toBe('aidar');
    expect(voiceForEngine('gigaedge', empty)).toBe('voice_2');
  });
});

describe('computeEngineFormState', () => {
  it('preserves saved engine when both are available', () => {
    const s = computeEngineFormState(
      cfg('silero', 'irina', 'baya'),
      BOTH_AVAILABLE,
    );
    expect(s.engine).toBe('silero');
    expect(s.piperVoice).toBe('irina');
    expect(s.sileroSpeaker).toBe('baya');
    expect(s.coercedAwayFromUnavailable).toBe(false);
  });

  it('coerces silero → piper when silero is unavailable', () => {
    const s = computeEngineFormState(
      cfg('silero', 'ruslan', 'xenia'),
      ONLY_PIPER,
    );
    expect(s.engine).toBe('piper');
    expect(s.coercedAwayFromUnavailable).toBe(true);
  });

  it('does not flag coercion when saved engine matches forced fallback', () => {
    // piper is unavailable but the saved engine was already silero → no coercion.
    const s = computeEngineFormState(
      cfg('silero', 'ruslan', 'baya'),
      ONLY_SILERO,
    );
    expect(s.engine).toBe('silero');
    expect(s.coercedAwayFromUnavailable).toBe(false);
  });

  it('falls back to piper when both are unavailable', () => {
    const s = computeEngineFormState(
      cfg('silero', 'ruslan', 'xenia'),
      NEITHER,
    );
    expect(s.engine).toBe('piper');
    // Coerced because saved engine was silero, fallback chose piper.
    expect(s.coercedAwayFromUnavailable).toBe(true);
  });

  it('uses defaults when config has empty voice fields', () => {
    const s = computeEngineFormState(
      cfg('piper', '', ''),
      BOTH_AVAILABLE,
    );
    expect(s.piperVoice).toBe('ruslan');
    expect(s.sileroSpeaker).toBe('aidar');
  });

  it('preserves a saved silero_native engine when it is available', () => {
    const s = computeEngineFormState(
      cfg('silero_native', 'ruslan', 'xenia'),
      ALL_AVAILABLE,
    );
    expect(s.engine).toBe('silero_native');
    expect(s.coercedAwayFromUnavailable).toBe(false);
  });

  it('coerces silero_native → piper when the bundle is not downloaded', () => {
    const s = computeEngineFormState(
      cfg('silero_native', 'ruslan', 'xenia'),
      BOTH_AVAILABLE,
    );
    expect(s.engine).toBe('piper');
    expect(s.coercedAwayFromUnavailable).toBe(true);
  });

  it('replaces a saved random speaker when the saved engine is silero_native', () => {
    const s = computeEngineFormState(
      cfg('silero_native', 'ruslan', 'random'),
      ALL_AVAILABLE,
    );
    expect(s.engine).toBe('silero_native');
    expect(s.sileroSpeaker).toBe('aidar');
  });

  it('preserves a saved teratts engine and its voice', () => {
    const s = computeEngineFormState(
      {
        engine: 'teratts',
        piper_voice: 'ruslan',
        speaker: 'xenia',
        teratts_voice: 'ru_f1',
        gigaedge_voice: 'voice_1',
          },
      ALL_AVAILABLE,
    );
    expect(s.engine).toBe('teratts');
    expect(s.terattsVoice).toBe('ru_f1');
    expect(s.coercedAwayFromUnavailable).toBe(false);
  });

  it('falls back from teratts when its bundle is missing', () => {
    const s = computeEngineFormState(
      {
        engine: 'teratts',
        piper_voice: 'ruslan',
        speaker: 'xenia',
        teratts_voice: 'ru_f1',
        gigaedge_voice: 'voice_1',
          },
      BOTH_AVAILABLE,
    );
    expect(s.engine).toBe('piper');
    expect(s.coercedAwayFromUnavailable).toBe(true);
    // The saved TeraTTS voice survives the fallback for the next flip back.
    expect(s.terattsVoice).toBe('ru_f1');
  });

  it('preserves a saved gigaedge engine and its voice', () => {
    const s = computeEngineFormState(cfg('gigaedge', 'ruslan', 'xenia'), ALL_AVAILABLE);
    expect(s.engine).toBe('gigaedge');
    expect(s.gigaEdgeVoice).toBe('voice_2');
    expect(s.coercedAwayFromUnavailable).toBe(false);
  });

  it('falls back from gigaedge when its bundle is missing', () => {
    const s = computeEngineFormState(
      {
        engine: 'gigaedge',
        piper_voice: 'ruslan',
        speaker: 'xenia',
        teratts_voice: 'ru_m5',
        gigaedge_voice: 'voice_1',
      },
      BOTH_AVAILABLE,
    );
    expect(s.engine).toBe('piper');
    expect(s.coercedAwayFromUnavailable).toBe(true);
    // The saved GigaEdge voice survives the fallback for the next flip back.
    expect(s.gigaEdgeVoice).toBe('voice_1');
  });

  it('coerces the new TeraTTSv2 default to Piper while its bundle is missing', () => {
    // Fresh configs now default to teratts; without the bundle the form shows
    // the Piper fallback and flags the coercion so the save keeps the default.
    const s = computeEngineFormState(cfg('teratts', 'ruslan', 'xenia'), BOTH_AVAILABLE);
    expect(s.engine).toBe('piper');
    expect(s.coercedAwayFromUnavailable).toBe(true);
  });

  it('keeps a saved random speaker for the ttsd engine', () => {
    const s = computeEngineFormState(
      cfg('silero', 'ruslan', 'random'),
      ALL_AVAILABLE,
    );
    expect(s.sileroSpeaker).toBe('random');
  });
});

describe('applyEngineChange', () => {
  const start = computeEngineFormState(
    cfg('piper', 'ruslan', 'xenia'),
    BOTH_AVAILABLE,
  );

  it('flips to the selected engine when available', () => {
    const next = applyEngineChange(start, 'silero', BOTH_AVAILABLE);
    expect(next.engine).toBe('silero');
    // Voices preserved across the flip.
    expect(next.piperVoice).toBe('ruslan');
    expect(next.sileroSpeaker).toBe('xenia');
  });

  it('rejects a flip to an unavailable engine', () => {
    const next = applyEngineChange(start, 'silero', ONLY_PIPER);
    expect(next).toEqual(start);
  });

  it('clears the coercion alert after a manual change', () => {
    const coerced = computeEngineFormState(
      cfg('silero', 'ruslan', 'xenia'),
      ONLY_PIPER,
    );
    expect(coerced.coercedAwayFromUnavailable).toBe(true);
    const next = applyEngineChange(coerced, 'piper', ONLY_PIPER);
    expect(next.coercedAwayFromUnavailable).toBe(false);
  });

  it('coerces the random speaker away when switching to silero_native', () => {
    const onSilero = computeEngineFormState(
      cfg('silero', 'ruslan', 'random'),
      ALL_AVAILABLE,
    );
    const next = applyEngineChange(onSilero, 'silero_native', ALL_AVAILABLE);
    expect(next.engine).toBe('silero_native');
    expect(next.sileroSpeaker).toBe('aidar');
  });

  it('keeps the random speaker when switching to engines that support it', () => {
    const next = applyEngineChange(start, 'silero', BOTH_AVAILABLE);
    expect(next.sileroSpeaker).toBe('xenia');
    const withRandom = { ...start, sileroSpeaker: 'random' };
    expect(applyEngineChange(withRandom, 'silero', BOTH_AVAILABLE).sileroSpeaker).toBe('random');
    // Piper does not use the Silero speaker at all — keep it for the round-trip.
    expect(applyEngineChange(withRandom, 'piper', BOTH_AVAILABLE).sileroSpeaker).toBe('random');
  });

  it('flips to GigaEdge and keeps its saved voice', () => {
    const next = applyEngineChange(start, 'gigaedge', ALL_AVAILABLE);
    expect(next.engine).toBe('gigaedge');
    expect(next.gigaEdgeVoice).toBe('voice_2');
  });
});

describe('buildSettingsPatch', () => {
  const values = {
    engine: 'piper' as const,
    piper_voice: 'ruslan',
    speaker: 'aidar',
    sample_rate: 24000,
    theme: 'dark' as const,
  };

  it('includes the engine on a normal save', () => {
    const patch = buildSettingsPatch(values, false);
    expect(patch.engine).toBe('piper');
    expect(patch.speaker).toBe('aidar');
  });

  it('omits the engine while the form is coerced away from an unavailable one', () => {
    // A coerced form shows the fallback engine; persisting it would overwrite
    // the saved engine (or the teratts default on a bundle-less fresh
    // install), so the patch must leave `engine` out.
    const patch = buildSettingsPatch(values, true);
    expect('engine' in patch).toBe(false);
    expect(patch.theme).toBe('dark');
  });

  it('keeps the TeraTTSv2 default out of a coerced save', () => {
    // The fresh-install default is teratts; a coerced form must not persist
    // the Piper fallback over it before the bundle exists.
    const patch = buildSettingsPatch({ ...values, engine: 'teratts' }, true);
    expect('engine' in patch).toBe(false);
  });
});
