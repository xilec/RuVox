/**
 * Display labels for a stored generation snapshot (issue #353).
 *
 * Extracted from `GenerationParamsDialog` so the viewer header and the
 * recording-parameters dialog render the same engine and voice names. Values
 * absent from the snapshot stay `ABSENT` — never guessed.
 */

import type { MessageKey } from '../i18n/ru';
import { RANDOM_SPEAKER } from './engineSelection';
import { sileroSpeakerLabel } from './sileroVoices';
import { gigaEdgeVoiceLabel } from './gigaedgeVoices';

type Translator = (
  key: MessageKey,
  params?: readonly (string | number)[],
) => string;

/** Retired Piper voice names, kept only to label stored history entries. */
const LEGACY_PIPER_VOICES: Readonly<Record<string, MessageKey>> = {
  denis: 'settings.piper_voice.denis',
  dmitri: 'settings.piper_voice.dmitri',
  irina: 'settings.piper_voice.irina',
  ruslan: 'settings.piper_voice.ruslan',
};
/** Placeholder for values the snapshot does not carry. */
export const ABSENT = '—';

/** `generation.engine` → localized engine name; unknown ids pass through. */
export function displayEngine(engine: string, tt: Translator): string {
  switch (engine) {
    case 'silero_native':
      return tt('generation.engine.silero_native');
    case 'piper':
      // Legacy id from stored history; never offered by the selector.
      return tt('generation.engine.piper');
    case 'silero':
      return tt('generation.engine.silero');
    case 'teratts':
      return tt('generation.engine.teratts');
    case 'gigaedge':
      return tt('generation.engine.gigaedge');
    default:
      return engine;
  }
}

/**
 * `generation.voice` → a display name that belongs to the engine that produced
 * the audio: legacy Piper voice names for old entries, Silero speaker names,
 * or the stored TeraTTS id. Ids the catalogue does not know fall back to the
 * stored id.
 */
export function displayVoice(
  engine: string,
  voice: string,
  tt: Translator,
): string {
  switch (engine) {
    case 'piper': {
      const key = LEGACY_PIPER_VOICES[voice];
      return key ? tt(key) : voice;
    }
    case 'silero':
    case 'silero_native':
      return voice === RANDOM_SPEAKER
        ? tt('settings.speaker.random')
        : sileroSpeakerLabel(voice);
    case 'teratts':
      // TeraTTS ids (`ru_m5`, ...) are already human-readable.
      return voice;
    case 'gigaedge':
      return gigaEdgeVoiceLabel(voice, tt);
    default:
      // Unknown engines keep the stored id rather than inventing a name.
      return voice;
  }
}
