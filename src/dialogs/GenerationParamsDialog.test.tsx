// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { MantineProvider } from '@mantine/core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { TextEntry } from '../lib/tauri';
import { makeGenerationParams, makeTextEntry } from '../test/factories';
import { useLocaleStore } from '../stores/locale';

vi.mock('@tauri-apps/plugin-clipboard-manager', () => ({
  writeText: vi.fn(),
}));

vi.mock('@mantine/notifications', () => ({
  notifications: { show: vi.fn(), hide: vi.fn() },
}));

import { GenerationParamsDialog } from './GenerationParamsDialog';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { notifications } from '@mantine/notifications';

const writeTextMock = vi.mocked(writeText);
const showMock = vi.mocked(notifications.show);

const SNAPSHOT = makeGenerationParams({
  model: { name: 'silero_v5_ru', sha256: 'ab12'.repeat(8) },
  code_block_mode: 'read',
  image_mode: 'describe_link',
  normalized_text_sha256: 'cd34'.repeat(8),
  audio_bytes: 1536 * 1024,
});

function makeEntry(overrides: Partial<TextEntry> = {}): TextEntry {
  return makeTextEntry({
    original_text: 'тест',
    format: null,
    created_at: '2026-08-01T10:00:00',
    audio_generated_at: '2026-08-01T10:00:05',
    audio_path: 'entry-1.opus',
    duration_sec: 75,
    generation_count: 1,
    generation: SNAPSHOT,
    ...overrides,
  });
}

describe('GenerationParamsDialog', () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    writeTextMock.mockReset().mockResolvedValue(undefined);
    showMock.mockReset();
    useLocaleStore.setState({ locale: 'ru' });
    host = document.createElement('div');
    document.body.appendChild(host);
    root = createRoot(host);
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
  });

  function render(entry: TextEntry | null): void {
    act(() => {
      root.render(
        <MantineProvider>
          <GenerationParamsDialog entry={entry} opened onClose={() => {}} />
        </MantineProvider>,
      );
    });
  }

  it('renders the snapshot with localized names and audio facts', () => {
    render(makeEntry({ source: 'url' }));

    const body = document.body.textContent ?? "";
    expect(body).toContain('Параметры записи');
    expect(body).toContain('Ссылка');
    expect(body).toContain('Silero (нативный)');
    expect(body).toContain('Xenia');
    expect(body).toContain('24000 Гц');
    expect(body).toContain('silero_v5_ru');
    expect(body).toContain('0.5.0');
    expect(body).toContain('читать');
    // sha256 display is shortened to 12 chars with an ellipsis.
    expect(body).toContain('ab12ab12ab12…');
    expect(body).toContain('Ogg Opus, 1.5 МБ');
    // 75 s → 1:15.
    expect(body).toContain('1:15');
  });

  it('renders the clipboard source localized', () => {
    render(makeEntry({ source: 'clipboard' }));
    expect(document.body.textContent ?? '').toContain('Буфер обмена');
  });

  it('renders absent values as a dash', () => {
    render(
      makeEntry({
        generation: {
          ...SNAPSHOT,
          model: null,
          sample_rate: null,
          audio_codec: null,
          audio_bytes: null,
          code_block_mode: null,
          image_mode: null,
          normalized_text_sha256: null,
        },
      }),
    );

    const body = document.body.textContent ?? '';
    expect(body).not.toContain('silero_v5_ru');
    // Every nulled row shows the placeholder: source, sample rate, model,
    // code-block mode, image mode, asset mode, text checksum, and the audio row.
    expect(body.split('—').length - 1).toBe(8);
  });

  it('renders the image narration mode from the snapshot', () => {
    render(makeEntry({ generation: makeGenerationParams({ image_mode: 'describe_link' }) }));
    const body = document.body.textContent ?? '';
    expect(body).toContain('Картинки');
    expect(body).toContain('описание и ссылка');
  });

  it('renders the hardlink mode and its fallback count', () => {
    render(makeEntry({ asset_mode: 'hardlink', asset_fallback_count: 2 }));

    const body = document.body.textContent ?? '';
    expect(body).toContain('Ресурсы');
    expect(body).toContain('Жёсткая ссылка');
    expect(body).toMatch(/Скопировано вместо ссылки\s*2/);
  });

  it('omits the fallback row for copies and entries without assets', () => {
    render(makeEntry({ asset_mode: 'copy', asset_fallback_count: 3 }));
    let body = document.body.textContent ?? '';
    expect(body).toContain('Копия');
    expect(body).not.toContain('Скопировано вместо ссылки');

    render(makeEntry({ asset_mode: null, asset_fallback_count: 3 }));
    body = document.body.textContent ?? '';
    expect(body).toContain('Ресурсы');
    expect(body).not.toContain('Скопировано вместо ссылки');
  });

  it('shows the legacy line for an entry without a snapshot', () => {
    render(makeEntry({ generation: null, generation_count: 0 }));

    const body = document.body.textContent ?? "";
    expect(body).toContain(
      'Параметры не записаны: аудио создано в более старой версии приложения.',
    );
    expect(body).toContain('—');
  });

  it('renders the measured synthesis cost alone when there was no save pass', () => {
    render(
      makeEntry({
        generation: makeGenerationParams({
          timings: { synthesis_ms: 211_400, total_ms: 211_400 },
        }),
      }),
    );

    const body = document.body.textContent ?? '';
    expect(body).toMatch(/Синтез речи\s*3:31/);
    // Nothing to add up when the engine encoded while it synthesized.
    expect(body).not.toContain('Сохранение записи');
    expect(body).not.toContain('Всего');
  });

  it('renders synthesis, save and total when the command encoded after synthesis', () => {
    render(
      makeEntry({
        generation: makeGenerationParams({
          timings: { synthesis_ms: 83_000, saving_ms: 1_500, total_ms: 84_500 },
        }),
      }),
    );

    const body = document.body.textContent ?? '';
    expect(body).toMatch(/Синтез речи\s*1:23/);
    expect(body).toMatch(/Сохранение записи\s*1,5 с/);
    expect(body).toMatch(/Всего\s*1:24/);
  });

  it('promotes a measurement that rounds up to a minute into the clock shape', () => {
    render(
      makeEntry({
        generation: makeGenerationParams({
          timings: { synthesis_ms: 59_960, saving_ms: 40, total_ms: 60_000 },
        }),
      }),
    );

    const body = document.body.textContent ?? '';
    // Rounding must not leave "60 с" (a minute without one) or a "0 с" that
    // reads like an unmeasured stage.
    expect(body).toMatch(/Синтез речи\s*1:00/);
    expect(body).toMatch(/Сохранение записи\s*0,0 с/);
    expect(body).toMatch(/Всего\s*1:00/);
  });

  it('omits the timing rows for snapshots written before the measurement existed', () => {
    render(makeEntry());

    const body = document.body.textContent ?? '';
    expect(body).not.toContain('Синтез речи');
    expect(body).not.toContain('Сохранение записи');
  });

  it('renders the entry id as the first row with the full UUID', () => {
    render(makeEntry({ id: '550e8400-e29b-41d4-a716-446655440000' }));

    const body = document.body.textContent ?? '';
    expect(body).toContain('ID');
    expect(body).toContain('550e8400-e29b-41d4-a716-446655440000');
    expect(
      document.querySelector('button[aria-label="Копировать"]'),
    ).not.toBeNull();
    // The id row precedes the snapshot rows (source first among them).
    expect(body.indexOf('550e8400-e29b-41d4-a716-446655440000')).toBeLessThan(
      body.indexOf('Ссылка') === -1 ? body.length : body.indexOf('Ссылка'),
    );
  });

  it('renders the entry id row for a legacy entry without a snapshot', () => {
    render(
      makeEntry({
        id: '550e8400-e29b-41d4-a716-446655440000',
        generation: null,
        generation_count: 0,
      }),
    );

    const body = document.body.textContent ?? '';
    expect(body).toContain('ID');
    expect(body).toContain('550e8400-e29b-41d4-a716-446655440000');
  });

  it('copies the full UUID to the clipboard without a success notification', async () => {
    render(makeEntry({ id: '550e8400-e29b-41d4-a716-446655440000' }));

    const button = document.querySelector<HTMLButtonElement>(
      'button[aria-label="Копировать"]',
    );
    expect(button).toBeDefined();
    await act(async () => {
      button?.click();
      await Promise.resolve();
    });

    expect(writeTextMock).toHaveBeenCalledWith('550e8400-e29b-41d4-a716-446655440000');
    expect(showMock).not.toHaveBeenCalled();
  });

  it('surfaces a clipboard failure as an error notification', async () => {
    writeTextMock.mockRejectedValue(new Error('clipboard down'));
    render(makeEntry({ id: '550e8400-e29b-41d4-a716-446655440000' }));

    const button = document.querySelector<HTMLButtonElement>(
      'button[aria-label="Копировать"]',
    );
    await act(async () => {
      button?.click();
      await Promise.resolve();
    });

    expect(showMock).toHaveBeenCalledWith(
      expect.objectContaining({ color: 'red' }),
    );
  });

  it('renders nothing without an entry', () => {
    render(null);
    expect(document.body.textContent).not.toContain('Параметры записи');
  });
});
