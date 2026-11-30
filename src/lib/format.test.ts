import { describe, expect, it } from 'vitest';

import { formatDuration, formatMb, formatSeconds } from './format';

describe('formatDuration', () => {
  it('renders minutes and seconds below an hour', () => {
    expect(formatDuration(0)).toBe('0:00');
    expect(formatDuration(75)).toBe('1:15');
    expect(formatDuration(3599.9)).toBe('59:59');
  });

  it('rolls over into hours instead of counting minutes past 59', () => {
    // A two-hour narration used to read "120:35" next to a player showing
    // "2:00:35"; both now come from the same shape.
    expect(formatDuration(3600)).toBe('1:00:00');
    expect(formatDuration(7235)).toBe('2:00:35');
  });

  it('clamps negative input', () => {
    expect(formatDuration(-5)).toBe('0:00');
  });
});

describe('formatSeconds', () => {
  it('keeps one decimal and follows the locale separator', () => {
    expect(formatSeconds(1.5, 'ru')).toBe('1,5');
    expect(formatSeconds(1.5, 'en')).toBe('1.5');
  });

  it('rounds to the nearest tenth, keeps one decimal and clamps input', () => {
    expect(formatSeconds(0.84, 'en')).toBe('0.8');
    expect(formatSeconds(-1, 'en')).toBe('0.0');
    expect(formatSeconds(2, 'ru')).toBe('2,0');
    expect(formatSeconds(59.9, 'en')).toBe('59.9');
  });
});

describe('formatMb', () => {
  it('renders megabytes with one decimal', () => {
    expect(formatMb(1536 * 1024)).toBe('1.5');
  });
});
