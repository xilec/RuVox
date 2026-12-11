import { describe, expect, it } from 'vitest';
import {
  QUALITY_BAR_SEGMENTS,
  engineMetric,
  formatArticleSeconds,
  formatPhraseLatency,
  formatSpeedFactor,
  qualityBarValue,
  signalBarValue,
} from './engineMetrics';

const ENGINE_IDS = ['teratts', 'gigaedge', 'silero_native', 'piper'] as const;

describe('engineMetrics', () => {
  it.each(ENGINE_IDS)('%s has a complete generated sample', (id) => {
    const metric = engineMetric(id);
    expect(metric, `${id} is in the generated summary`).toBeDefined();
    expect(metric!.quality).toBeGreaterThanOrEqual(20);
    expect(metric!.quality).toBeLessThanOrEqual(100);
expect(Number.isInteger(metric!.quality)).toBe(true);
    expect(metric!.signal).toBeGreaterThanOrEqual(0);
    expect(metric!.signal).toBeLessThanOrEqual(100);
    expect(Number.isInteger(metric!.signal)).toBe(true);
    const bar = qualityBarValue(metric!.quality);
    expect(bar).toBeGreaterThan(0);
    expect(bar).toBeLessThanOrEqual(QUALITY_BAR_SEGMENTS);
    expect(Number.isInteger(bar)).toBe(true);
    const signalBar = signalBarValue(metric!.signal);
    expect(signalBar).toBeGreaterThanOrEqual(0);
    expect(signalBar).toBeLessThanOrEqual(QUALITY_BAR_SEGMENTS);
    expect(Number.isInteger(signalBar)).toBe(true);
    expect(metric!.speed_x).toBeGreaterThan(0);
    expect(metric!.short_ms).toBeGreaterThan(0);
    expect(metric!.voices.length).toBeGreaterThan(0);
    expect(metric!.sample_size).toBe(metric!.voices.length);
    expect(metric!.measured_at).toMatch(/^\d{4}-\d{2}-\d{2}T/);
    expect(metric!.machine.length).toBeGreaterThan(0);
    expect(metric!.corpus.length).toBeGreaterThan(0);
    expect(metric!.quality_corpus).toBe('quality-v1');
  });

  it('returns undefined for an engine that was not measured', () => {
    expect(engineMetric('unmeasured_engine')).toBeUndefined();
  });
});

describe('engineMetrics formatters', () => {
  it('switches speed precision at ten and uses the locale separator', () => {
    expect(formatSpeedFactor(9.94, 'ru')).toBe('9,9');
    expect(formatSpeedFactor(10.04, 'ru')).toBe('10');
    expect(formatSpeedFactor(10.04, 'en')).toBe('10');
  });

  it('switches phrase latency from milliseconds to seconds', () => {
    expect(formatPhraseLatency(999, 'ru')).toEqual({ value: '999', unit: 'ms' });
    expect(formatPhraseLatency(1000, 'ru')).toEqual({ value: '1,0', unit: 's' });
  });

  it('turns the quality score into 20 bar segments', () => {
    expect(qualityBarValue(20)).toBe(4);
    expect(qualityBarValue(58)).toBe(12);
    expect(qualityBarValue(81)).toBe(16);
    expect(qualityBarValue(82)).toBe(16);
    expect(qualityBarValue(83)).toBe(17);
    expect(qualityBarValue(100)).toBe(20);

    expect(signalBarValue(0)).toBe(0);
    expect(signalBarValue(36)).toBe(7);
    expect(signalBarValue(66)).toBe(13);
    expect(signalBarValue(73)).toBe(15);
    expect(signalBarValue(100)).toBe(20);
  });

  it('turns a realtime factor into a ten-minute article duration', () => {
    expect(formatArticleSeconds(19.325, 'ru')).toBe('31');
    expect(formatArticleSeconds(25.162, 'ru')).toBe('24');
    expect(formatArticleSeconds(141.669, 'ru')).toBe('4,2');
    expect(formatArticleSeconds(40.12, 'en')).toBe('15');
  });
});
