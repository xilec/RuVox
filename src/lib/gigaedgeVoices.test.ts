import { describe, expect, it } from 'vitest';

import { GIGAEDGE_VOICES, gigaEdgeVoiceLabel } from './gigaedgeVoices';
import { translate } from './i18n';
import type { MessageKey } from '../i18n/ru';

const translator = (locale: 'ru' | 'en') => (key: MessageKey) => translate(locale, key);

describe('gigaEdgeVoiceLabel', () => {
  it('localizes both bundled voices', () => {
    expect(gigaEdgeVoiceLabel('voice_1', translator('ru'))).toBe('Женский');
    expect(gigaEdgeVoiceLabel('voice_2', translator('ru'))).toBe('Мужской');
    expect(gigaEdgeVoiceLabel('voice_1', translator('en'))).toBe('Female');
    expect(gigaEdgeVoiceLabel('voice_2', translator('en'))).toBe('Male');
  });

  it('falls back to the stored id for an unknown voice', () => {
    expect(gigaEdgeVoiceLabel('voice_9', translator('ru'))).toBe('voice_9');
  });

  it('keeps the catalogue in manifest order', () => {
    expect(GIGAEDGE_VOICES.map((voice) => voice.id)).toEqual(['voice_1', 'voice_2']);
  });
});
