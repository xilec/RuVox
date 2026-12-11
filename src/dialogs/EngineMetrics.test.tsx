// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { MantineProvider } from '@mantine/core';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import {
  engineMetric,
  qualityBarValue,
  signalBarValue,
  type EngineMetric,
} from '../lib/engineMetrics';
import { useLocaleStore } from '../stores/locale';
import { EngineMetrics } from './EngineMetrics';

const QUALITY_HINT =
  'Сводная оценка: разборчивость, шум, естественность, просодия, клиппинг. Русские голоса, среднее по двум лучшим. Детерминированный замер без VITS-шума; в обычном режиме звук может немного отличаться.';

let container: HTMLDivElement;
let root: Root;

function render(metric: EngineMetric | undefined) {
  act(() => {
    root.render(
      <MantineProvider>
        <EngineMetrics metric={metric} />
      </MantineProvider>,
    );
  });
}

beforeEach(() => {
  useLocaleStore.setState({ locale: 'ru' });
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

describe('EngineMetrics', () => {
  it('feeds the bar and the speed line from the generated summary', () => {
    const metric = engineMetric('teratts');
    expect(metric, 'teratts is benchmarked').toBeDefined();
    render(metric);

    const bar = document.querySelector<HTMLElement>('[data-quality-bar]');
    expect(bar, 'quality bar rendered').toBeTruthy();
    expect(Number(bar!.dataset.qualityValue)).toBe(
      qualityBarValue(metric!.quality),
    );
    const qualityLabel = bar!.getAttribute('aria-label') ?? '';
    expect(qualityLabel).toContain(QUALITY_HINT);
    expect(qualityLabel).toContain(`${metric!.quality} / 100`);
    expect(qualityLabel).not.toContain(metric!.machine);
    expect(qualityLabel).not.toContain('Замер');
    const signalBar = document.querySelector<HTMLElement>('[data-signal-bar]');
    expect(signalBar, 'signal bar rendered').toBeTruthy();
    expect(Number(signalBar!.dataset.signalValue)).toBe(
      signalBarValue(metric!.signal),
    );
    const signalLabel = signalBar!.getAttribute('aria-label') ?? '';
    expect(signalLabel).toContain('SIGMOS P.804');
    expect(signalLabel).toContain(`${metric!.signal} / 100`);

    const speedLabel =
      document.querySelector<HTMLElement>('[aria-label*="10-минутная"]')?.getAttribute(
        'aria-label',
      ) ?? '';
    expect(speedLabel).toContain('×');
    expect(speedLabel).toContain('10-минутная статья');
    expect(speedLabel).toContain('короткой фразы');
    expect(speedLabel).not.toContain('корпус');
    expect(speedLabel).not.toContain(metric!.machine);

    const text = document.body.textContent ?? '';
expect(text).toContain('Качество');
expect(text).toContain('Шум');
    expect(text).toContain('Скорость');
    expect(text).toContain(`${metric!.quality} / 100`);
    expect(text).toMatch(/×[\d,]+ на статье/);
    expect(text).toMatch(/[\d,]+ (мс|с) на фразе/);
  });

  it('shows no data instead of a zero bar when the engine is not measured', () => {
    render(undefined);

    expect(document.querySelectorAll('[data-quality-bar]').length).toBe(0);
    expect(document.querySelectorAll('[data-signal-bar]').length).toBe(0);
    const text = document.body.textContent ?? '';
expect(text).toContain('Качество');
expect(text).toContain('Шум');
    expect(text).toContain('Скорость');
    expect(text).toContain('нет данных');
  });
});
