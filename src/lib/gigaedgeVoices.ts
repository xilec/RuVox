import type { MessageKey } from '../i18n/ru';

/**
 * GigaEdge voice catalogue: the two voices the model bundle ships. Unlike the
 * Piper and Silero catalogues the ids are model internals (`voice_1`,
 * `voice_2`) rather than pronounceable names, so the label is localized and
 * resolved through the active catalog at render time. Hand-mirrored from the
 * installed bundle manifest (`get_gigaedge_voices`); an id the catalogue does
 * not know keeps its stored form instead of being guessed.
 */

export interface GigaEdgeVoice {
  id: string;
  /** Catalog key of the display label (localized at render time). */
  key: MessageKey;
}

export const GIGAEDGE_VOICES: readonly GigaEdgeVoice[] = [
  { id: 'voice_1', key: 'settings.gigaedge_voice.voice_1' },
  { id: 'voice_2', key: 'settings.gigaedge_voice.voice_2' },
];

/** `gigaedge_voice` config default (matches the storage schema). */
export const DEFAULT_GIGAEDGE_VOICE = 'voice_2';

type Translator = (key: MessageKey, params?: readonly (string | number)[]) => string;

/** Display name for a stored GigaEdge voice id; unknown ids fall back to the
 *  stored id. */
export function gigaEdgeVoiceLabel(voice: string, tt: Translator): string {
  const known = GIGAEDGE_VOICES.find((entry) => entry.id === voice);
  return known ? tt(known.key) : voice;
}
