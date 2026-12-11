// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { MantineProvider } from '@mantine/core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type {
  AccentStatus,
  BundleDownloadProgressPayload,
  BundleDownloadFinishedPayload,
  ModelStatus,
} from '../lib/tauri';
import { engineMetric, qualityBarValue, signalBarValue } from '../lib/engineMetrics';

const {
  getModelStatus,
  getAccentStatus,
  installAccentComponent,
  deleteAccentComponent,
  eventHandlers,
} = vi.hoisted(() => ({
  getModelStatus: vi.fn<() => Promise<ModelStatus>>(),
  getAccentStatus: vi.fn<() => Promise<AccentStatus>>(),
  installAccentComponent: vi.fn<(variant: string) => Promise<void>>(),
  deleteAccentComponent: vi.fn<() => Promise<number>>(),
  eventHandlers: {
    bundleDownloadProgress: null as null | ((payload: BundleDownloadProgressPayload) => void),
    bundleDownloadFinished: null as null | ((payload: BundleDownloadFinishedPayload) => void),
  },
}));

vi.mock('../lib/tauri', () => ({
  ACCENT_COMPONENT_ID: 'ruaccent-nn',
  commands: {
    getModelStatus,
    getAccentStatus,
    installAccentComponent,
    deleteAccentComponent,
    installModelAsset: vi.fn().mockResolvedValue(undefined),
    deleteModelAsset: vi.fn().mockResolvedValue(0),
    skipModelUpdate: vi.fn().mockResolvedValue(undefined),
  },
  events: {
    bundleDownloadStarted: () => Promise.resolve(() => {}),
    bundleDownloadProgress: (handler: (payload: BundleDownloadProgressPayload) => void) => {
      eventHandlers.bundleDownloadProgress = handler;
      return Promise.resolve(() => {});
    },
    bundleDownloadFinished: (handler: (payload: BundleDownloadFinishedPayload) => void) => {
      eventHandlers.bundleDownloadFinished = handler;
      return Promise.resolve(() => {});
    },
  },
}));

vi.mock('@mantine/notifications', () => ({
  notifications: { show: vi.fn() },
}));

import { ModelAssetsDialog } from './ModelAssets';

const status: ModelStatus = {
  total_bytes: 1234,
  channel_error: null,
  checked_at: null,
  assets: [
    {
      id: 'silero_native',
      kind: 'bundle',
      installed: true,
      active: true,
      installed_version: 'v5_ru',
      model_id: 'v5_ru',
      upstream_revision: null,
      bundled_voices: ['aidar', 'baya'],
      installed_bytes: 1000,
      latest_version: 'v5_ru-2',
      latest_bytes: 1100,
      update_available: true,
      skipped: false,
      deletable: false,
      error: null,
    },
    {
      id: 'gigaedge',
      kind: 'bundle',
      installed: true,
      active: false,
      installed_version: '1',
      model_id: 'gigaedge-ru',
      upstream_revision: 'abc12345',
      bundled_voices: ['voice_1', 'voice_2'],
      installed_bytes: 220 * 1024 * 1024,
      latest_version: '1',
      latest_bytes: 220 * 1024 * 1024,
      update_available: false,
      skipped: false,
      deletable: true,
      error: null,
    },
  ],
};

const accentMissing: AccentStatus = { installed: false, variant: null, bytes: 0 };
const accentInt8: AccentStatus = { installed: true, variant: 'int8', bytes: 144301530 };

let container: HTMLDivElement;
let root: Root;

function renderDialog() {
  act(() => {
    root.render(
      <MantineProvider>
        <ModelAssetsDialog opened onClose={() => {}} onAvailabilityChanged={() => {}} />
      </MantineProvider>,
    );
  });
}

/** Accent card root: scopes queries to the component card, not the tables. */
function accentCard(): HTMLElement {
  const card = document.querySelector<HTMLElement>('[data-accent-card]');
  expect(card, 'accent card rendered').toBeTruthy();
  return card!;
}

beforeEach(() => {
  getModelStatus.mockResolvedValue(status);
  getAccentStatus.mockReset();
  getAccentStatus.mockResolvedValue(accentMissing);
  installAccentComponent.mockReset();
  installAccentComponent.mockResolvedValue(undefined);
  deleteAccentComponent.mockReset();
  deleteAccentComponent.mockResolvedValue(accentInt8.bytes);
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.clearAllMocks();
});

describe('ModelAssetsDialog', () => {
  it('shows the unified fields and explains the active-bundle restriction', async () => {
    renderDialog();

    await vi.waitFor(() => {
      expect(document.body.textContent).toContain('Silero (нативный)');
    });

    const text = document.body.textContent ?? '';
    expect(text).toContain('Silero (нативный)');
    expect(text).toContain('v5_ru-2');
    expect(document.querySelectorAll('[data-active-icon]').length).toBe(1);
    expect(text).not.toContain('Piper');
    // Every engine row feeds its bars from the generated benchmark summary.
    const bars = [...document.querySelectorAll<HTMLElement>('[data-quality-bar]')];
    expect(bars.length).toBe(3);
    const measured = ['silero_native', 'teratts', 'gigaedge']
      .flatMap((id) => {
        const metric = engineMetric(id);
        return metric ? [qualityBarValue(metric.quality)] : [];
      })
      .sort((a, b) => a - b);
    const rendered = bars
      .map((bar) => Number(bar.dataset.qualityValue))
      .sort((a, b) => a - b);
    expect(rendered).toEqual(measured);
    const signalBars = [
      ...document.querySelectorAll<HTMLElement>('[data-signal-bar]'),
    ];
    expect(signalBars.length).toBe(3);
    const measuredSignals = ['silero_native', 'teratts', 'gigaedge']
      .flatMap((id) => {
        const metric = engineMetric(id);
        return metric ? [signalBarValue(metric.signal)] : [];
      })
      .sort((a, b) => a - b);
    const renderedSignals = signalBars
      .map((bar) => Number(bar.dataset.signalValue))
      .sort((a, b) => a - b);
    expect(renderedSignals).toEqual(measuredSignals);
    expect(text).toContain('Особенности');
    expect(text).toContain('Самый быстрый');
    expect(text).toContain('на статье');
    expect(text).toContain('на фразе');
  });

  it('shows the GigaEdge bundle with its version, model and both voices', async () => {
    renderDialog();

    await vi.waitFor(() => {
      expect(document.body.textContent).toContain('GigaEdge');
    });

    const text = document.body.textContent ?? '';
    expect(text).toContain('Версия: 1');
    expect(text).toContain('gigaedge-ru');
    expect(text).toContain('abc12345');
    expect(text).toContain('voice_1, voice_2');
    // Two bundle rows, two approximate quality bars; the retired Piper row
    // and its voice expander are gone.
    expect(document.querySelectorAll('[data-quality-bar]').length).toBe(2);
  });

  it('shows a visible result after checking for updates', async () => {
    renderDialog();

    await vi.waitFor(() => {
      expect(document.body.textContent).toContain('Silero (нативный)');
    });

    const button = [...document.querySelectorAll('button')].find((item) =>
      (item.textContent ?? '').includes('Проверить обновления'),
    );
    expect(button, 'check button rendered').toBeTruthy();
    act(() => button!.click());

    await vi.waitFor(() => {
      expect(getModelStatus).toHaveBeenCalledWith(true);
      expect(document.body.textContent).toContain('Доступно обновлений: 1');
    });
  });
});

describe('ModelAssetsDialog accent component', () => {
  it('offers the three variants with int8 recommended on a fresh install', async () => {
    renderDialog();

    await vi.waitFor(() => {
      expect(accentCard().textContent).toContain('Не установлен — ударения расставляет словарь.');
    });

    const text = accentCard().textContent ?? '';
    expect(text).toContain('Не скачивать');
    expect(text).toContain('int8 (~150 МБ)');
    expect(text).toContain('fp32 (~500 МБ)');
    expect(text).toContain('int8 — рекомендуемый вариант');
    expect(text).toContain('Не установлен — ударения расставляет словарь.');
    expect(getAccentStatus).toHaveBeenCalled();
  });

  it('shows the installed variant with its size and a delete action', async () => {
    getAccentStatus.mockResolvedValue(accentInt8);
    renderDialog();

    await vi.waitFor(() => {
      expect(accentCard().textContent).toContain('Установлен int8');
    });

    const text = accentCard().textContent ?? '';
    expect(text).toContain('138 МБ');
    const deleteButton = [...accentCard().querySelectorAll('button')].find(
      (button) => (button.textContent ?? '').trim() === 'Удалить',
    );
    expect(deleteButton, 'delete action rendered').toBeTruthy();
    expect(deleteButton!.hasAttribute('disabled')).toBe(false);
  });

  it('reports download progress and locks the choice until the install settles', async () => {
    let finishInstall: (() => void) | undefined;
    installAccentComponent.mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          finishInstall = () => resolve();
        }),
    );
    renderDialog();
    await vi.waitFor(() => {
      expect(accentCard().textContent).toContain('Не установлен');
    });

    const fp32 = accentCard().querySelector<HTMLInputElement>('input[value="fp32"]');
    expect(fp32, 'fp32 option rendered').toBeTruthy();
    act(() => fp32!.click());

    await vi.waitFor(() => {
      expect(installAccentComponent).toHaveBeenCalledWith('fp32');
    });
    // The request is still in flight: the choice must be locked before any
    // progress event arrives, otherwise a second download can start.
    const pendingInput =
      accentCard().querySelector<HTMLInputElement>('input[value="fp32"]');
    expect(pendingInput!.disabled, 'locked while the install runs').toBe(true);

    act(() => {
      eventHandlers.bundleDownloadProgress?.({
        engine: 'ruaccent-nn',
        file: 'nn_omograph/model.int8.onnx',
        file_idx: 4,
        total_files: 16,
        downloaded_bytes: 50,
        total_bytes: 100,
      });
    });

    await vi.waitFor(() => {
      expect(accentCard().textContent).toContain(
        'Скачивание: nn_omograph/model.int8.onnx (28%)',
      );
    });
    const fp32Input = accentCard().querySelector<HTMLInputElement>('input[value="fp32"]');
    expect(fp32Input!.disabled, 'the three-way choice is locked while downloading').toBe(true);

    act(() => finishInstall!());
    await vi.waitFor(() => {
      expect(installAccentComponent).toHaveBeenCalledTimes(1);
    });
  });

  it('explains a failed probe and retries it', async () => {
    getAccentStatus
      .mockRejectedValueOnce(new Error('ipc failed'))
      .mockResolvedValue(accentMissing);
    renderDialog();

    await vi.waitFor(() => {
      expect(accentCard().textContent).toContain(
        'Не удалось проверить состояние акцентуатора.',
      );
    });

    const retry = [...accentCard().querySelectorAll('button')].find(
      (button) => (button.textContent ?? '').trim() === 'Повторить',
    );
    expect(retry, 'retry action rendered').toBeTruthy();
    act(() => retry!.click());

    await vi.waitFor(() => {
      expect(accentCard().textContent).toContain('Не установлен');
    });
    expect(accentCard().textContent).not.toContain('Не удалось проверить состояние');
    expect(getAccentStatus).toHaveBeenCalledTimes(2);
  });

  it('returns to the fresh state after deleting the component', async () => {
    getAccentStatus.mockResolvedValueOnce(accentInt8);
    getAccentStatus.mockResolvedValue(accentMissing);
    renderDialog();

    await vi.waitFor(() => {
      expect(accentCard().textContent).toContain('Установлен int8');
    });

    const deleteButton = [...accentCard().querySelectorAll('button')].find(
      (button) => (button.textContent ?? '').trim() === 'Удалить',
    );
    act(() => deleteButton!.click());

    const dialog = await vi.waitFor(() => {
      const found = [...document.querySelectorAll<HTMLElement>('[role="dialog"]')].find(
        (element) => (element.textContent ?? '').includes('Удалить акцентуатор?'),
      );
      expect(found, 'confirmation dialog rendered').toBeTruthy();
      return found!;
    });
    const confirm = [...dialog.querySelectorAll('button')].find(
      (button) => (button.textContent ?? '').trim() === 'Удалить',
    );
    expect(confirm, 'confirm button rendered').toBeTruthy();

    await act(async () => {
      confirm!.click();
      await Promise.resolve();
    });

    await vi.waitFor(() => {
      expect(deleteAccentComponent).toHaveBeenCalledTimes(1);
      expect(accentCard().textContent).toContain('Не установлен');
      expect(accentCard().textContent).not.toContain('Установлен int8');
    });
  });

  it('shows a localized error when the download fails', async () => {
    installAccentComponent.mockRejectedValue({
      type: 'internal',
      code: 'bundle_checksum_failed',
      params: [],
    });
    renderDialog();
    await vi.waitFor(() => {
      expect(accentCard().textContent).toContain('Не установлен');
    });

    const int8 = accentCard().querySelector<HTMLInputElement>('input[value="int8"]');
    act(() => int8!.click());

    await vi.waitFor(() => {
      expect(accentCard().textContent).toContain('Файл модели повреждён; обновление отменено.');
    });
    expect(accentCard().textContent).toContain('Не удалось скачать акцентуатор');
  });
});
