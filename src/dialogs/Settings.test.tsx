// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { MantineProvider } from '@mantine/core';
import type { UIConfig, UIConfigPatch } from '../lib/tauri';
import { SettingsModal } from './Settings';

const {
  getConfig,
  getAvailableEngines,
  getTerattsVoices,
  getGigaEdgeVoices,
  downloadGigaEdgeBundle,
  updateConfig,
  showNotification,
  eventHandlers,
  getAccentStatus,
} = vi.hoisted(() => ({
  getConfig: vi.fn<() => Promise<UIConfig>>(),
  getAvailableEngines: vi.fn(),
  getTerattsVoices: vi.fn<() => Promise<string[]>>(),
  getGigaEdgeVoices: vi.fn<() => Promise<string[]>>(),
  downloadGigaEdgeBundle: vi.fn<() => Promise<void>>().mockResolvedValue(undefined),
  updateConfig: vi.fn<(patch: UIConfigPatch) => Promise<void>>().mockResolvedValue(undefined),
  showNotification: vi.fn(),
  getAccentStatus: vi.fn().mockResolvedValue({ installed: false, variant: null, bytes: 0 }),
  /** Handlers the model inventory subscribes to, so a test can emit one. */
  eventHandlers: {
    bundleDownloadStarted: null as null | ((payload: { engine: string }) => void),
    bundleDownloadProgress: null as null | ((payload: {
      engine: string;
      file: string;
      file_idx: number;
      total_files: number;
      downloaded_bytes: number;
      total_bytes: number;
      skipped?: boolean;
    }) => void),
    bundleDownloadFinished: null as null | ((payload: { engine: string; ok: boolean }) => void),
  },
}));

vi.mock('@mantine/notifications', () => ({
  notifications: { show: showNotification },
}));

vi.mock('../lib/tauri', () => ({
  ACCENT_COMPONENT_ID: 'ruaccent-nn',
  commands: {
    getConfig,
    getAvailableEngines,
    getTerattsVoices,
    getGigaEdgeVoices,
    updateConfig,
    getCacheDir: vi.fn().mockResolvedValue(''),
    getLogDir: vi.fn().mockResolvedValue(''),
    downloadSileroNativeBundle: vi.fn().mockResolvedValue(undefined),
    downloadTerattsBundle: vi.fn().mockResolvedValue(undefined),
    downloadGigaEdgeBundle,
    getModelStatus: vi.fn().mockResolvedValue({
      assets: [],
      total_bytes: 0,
      channel_error: null,
      checked_at: null,
    }),
    installModelAsset: vi.fn().mockResolvedValue(undefined),
    deleteModelAsset: vi.fn().mockResolvedValue(0),
    skipModelUpdate: vi.fn().mockResolvedValue(undefined),
    getAccentStatus,
    clearCache: vi.fn(),
    getDictionaries: vi.fn().mockResolvedValue([]),
    saveDictionary: vi.fn().mockResolvedValue(undefined),
    importDictionary: vi.fn(),
    exportDictionary: vi.fn().mockResolvedValue(undefined),
    pickDictionaryImportPath: vi.fn().mockResolvedValue(null),
    pickDictionaryExportPath: vi.fn().mockResolvedValue(null),
  },
  events: {
    bundleDownloadStarted: (handler: (payload: { engine: string }) => void) => {
      eventHandlers.bundleDownloadStarted = handler;
      return Promise.resolve(() => {});
    },
    bundleDownloadProgress: (handler: (payload: {
      engine: string;
      file: string;
      file_idx: number;
      total_files: number;
      downloaded_bytes: number;
      total_bytes: number;
      skipped?: boolean;
    }) => void) => {
      eventHandlers.bundleDownloadProgress = handler;
      return Promise.resolve(() => {});
    },
    bundleDownloadFinished: (handler: (payload: { engine: string; ok: boolean }) => void) => {
      eventHandlers.bundleDownloadFinished = handler;
      return Promise.resolve(() => {});
    },
  },
}));

vi.mock('../lib/updater', () => ({
  updaterSupported: vi.fn().mockResolvedValue(false),
  checkForUpdatesManual: vi.fn(),
}));

vi.mock('@tauri-apps/plugin-opener', () => ({
  revealItemInDir: vi.fn(),
}));

vi.mock('@tauri-apps/api/app', () => ({
  getVersion: vi.fn().mockResolvedValue('0.0.0-test'),
}));

function makeConfig(overrides: Partial<UIConfig> = {}): UIConfig {
  return {
    speaker: 'aidar',
    sample_rate: 24000,
    speech_rate: 1.0,
    notify_on_ready: true,
    notify_on_error: true,
    text_format: 'plain',
    max_cache_size_mb: 500,
    code_block_mode: 'brief',
    image_mode: 'describe',
    import_asset_mode: 'hardlink',
    english_reading: 'auto',
    reading_width: 'narrow',
    reading_scale: 100,
    theme: 'auto',
    language: 'ru',
    window_geometry: null,
    preview_dialog_enabled: true,
    hide_to_tray_on_close: false,
    media_keys_enabled: true,
    important_entries_on_top: true,
    engine: 'silero_native',
    teratts_voice: 'ru_m5',
    gigaedge_voice: 'voice_2',
    ...overrides,
  };
}

/** Availability map with TeraTTS selectable, for the voice-selector tests. */
function terattsAvailable() {
  return {
    silero: { available: false, reason: null, reads_latin_natively: false },
    silero_native: { available: true, reason: null, reads_latin_natively: false },
    teratts: { available: true, reason: null, reads_latin_natively: true },
    gigaedge: {
      available: false,
      reason: { code: 'gigaedge.bundle_missing' },
      reads_latin_natively: false,
    },
  };
}

/** Availability map with GigaEdge selectable, for its voice-selector tests. */
function gigaedgeAvailable() {
  return {
    silero: { available: false, reason: null, reads_latin_natively: false },
    silero_native: { available: true, reason: null, reads_latin_natively: false },
    teratts: { available: true, reason: null, reads_latin_natively: true },
    gigaedge: { available: true, reason: null, reads_latin_natively: false },
  };
}

describe('SettingsModal code block narration', () => {
  let container: HTMLElement | null = null;
  let root: Root | null = null;

  beforeEach(() => {
    getConfig.mockResolvedValue(makeConfig());
    getTerattsVoices.mockResolvedValue([]);
    getGigaEdgeVoices.mockResolvedValue([]);
    eventHandlers.bundleDownloadStarted = null;
    eventHandlers.bundleDownloadProgress = null;
    eventHandlers.bundleDownloadFinished = null;
    getAvailableEngines.mockResolvedValue({
      silero: { available: false, reason: null, reads_latin_natively: false },
      silero_native: { available: true, reason: null, reads_latin_natively: false },
      teratts: { available: false, reason: { code: 'teratts.bundle_missing' }, reads_latin_natively: true },
      gigaedge: {
        available: false,
        reason: { code: 'gigaedge.bundle_missing' },
        reads_latin_natively: false,
      },
    });
  });

  afterEach(() => {
    act(() => root?.unmount());
    container?.remove();
    container = null;
    root = null;
    vi.clearAllMocks();
  });

  const renderDialog = async () => {
    const el = document.createElement('div');
    document.body.appendChild(el);
    container = el;
    const r = createRoot(el);
    root = r;
    await act(async () => {
      r.render(
        <MantineProvider>
          <SettingsModal opened onClose={() => {}} />
        </MantineProvider>,
      );
      await Promise.resolve();
    });
  };

  const clickSave = async () => {
    const save = [...document.querySelectorAll('button')].find((b) =>
      (b.textContent ?? '').includes('Сохранить'),
    );
    expect(save, 'save button rendered').toBeTruthy();
    await act(async () => {
      save!.click();
      await Promise.resolve();
    });
  };

  /** Settings is split into sections; open the one that owns a control. */
  const openSection = async (section: string) => {
    const button = document.getElementById(`settings-nav-${section}`);
    expect(button, `settings section ${section} rendered`).toBeTruthy();
    await act(async () => {
      button!.click();
      await Promise.resolve();
    });
  };

  /**
   * Open the TeraTTS voice dropdown (its input mirrors the selected id) and
   * read the options of *that* listbox — closed selects also keep role=option
   * nodes in the document.
   */
  const openVoiceOptions = async (selected: string): Promise<(string | null)[]> => {
    const select = document.querySelector<HTMLInputElement>(`input[value="${selected}"]`);
    expect(select, 'TeraTTS voice selector rendered').toBeTruthy();
    await act(async () => {
      select!.click();
      await Promise.resolve();
    });
    const listId = select!.getAttribute('aria-controls');
    expect(listId, 'voice dropdown opened').toBeTruthy();
    const listbox = document.getElementById(listId!);
    return [...(listbox?.querySelectorAll('[role="option"]') ?? [])].map((o) => o.textContent);
  };

  /** Opens the GigaEdge voice select by the label the form renders for it. */
  const openGigaEdgeVoiceOptions = async (): Promise<(string | null)[]> => {
    const labelEl = [...document.querySelectorAll('label')].find(
      (candidate) => candidate.textContent?.trim() === 'Голос GigaEdge',
    );
    const select = labelEl?.htmlFor
      ? (document.getElementById(labelEl.htmlFor) as HTMLInputElement | null)
      : null;
    expect(select, 'GigaEdge voice selector rendered').toBeTruthy();
    await act(async () => {
      select!.click();
      await Promise.resolve();
    });
    const listId = select!.getAttribute('aria-controls');
    expect(listId, 'GigaEdge voice dropdown opened').toBeTruthy();
    const listbox = document.getElementById(listId!);
    return [...(listbox?.querySelectorAll('[role="option"]') ?? [])].map((o) => o.textContent);
  };

  /** Selected value of the segmented control with this `name`. */
  const activeSegment = (name: string, values: readonly string[]) => {
    for (const value of values) {
      const input = document.querySelector<HTMLInputElement>(
        `input[name="${name}"][value="${value}"]`,
      );
      const label = input?.parentElement?.querySelector('label');
      if (label?.hasAttribute('data-active')) return value;
    }
    return null;
  };

  it('renders the saved mode as the selected segment', async () => {
    getConfig.mockResolvedValue(makeConfig({ code_block_mode: 'read' }));
    await renderDialog();
    await openSection('reading');

    expect(activeSegment('code_block_mode', ['brief', 'read'])).toBe('read');
  });

  it('submits the picked mode in the config patch', async () => {
    await renderDialog();
    await openSection('reading');

    const segment = document.querySelector<HTMLInputElement>('input[value="read"]');
    expect(segment, 'segment rendered').toBeTruthy();
    await act(async () => {
      segment!.click();
      await Promise.resolve();
    });
    await clickSave();

    const patch = updateConfig.mock.calls[0][0];
    expect(patch.code_block_mode).toBe('read');
  });

  it('keeps the saved mode in the patch when untouched', async () => {
    await renderDialog();
    await clickSave();

    const patch = updateConfig.mock.calls[0][0];
    expect(patch.code_block_mode).toBe('brief');
  });

  it('renders the saved image mode as the selected segment', async () => {
    getConfig.mockResolvedValue(makeConfig({ image_mode: 'skip' }));
    await renderDialog();
    await openSection('reading');

    expect(activeSegment('image_mode', ['skip', 'describe', 'describe_link'])).toBe('skip');
  });

  it('submits the picked image mode in the config patch', async () => {
    await renderDialog();
    await openSection('reading');

    const segment = document.querySelector<HTMLInputElement>('input[value="describe_link"]');
    expect(segment, 'segment rendered').toBeTruthy();
    await act(async () => {
      segment!.click();
      await Promise.resolve();
    });
    await clickSave();

    const patch = updateConfig.mock.calls[0][0];
    expect(patch.image_mode).toBe('describe_link');
  });

  it('keeps the saved image mode in the patch when untouched', async () => {
    await renderDialog();
    await clickSave();

    const patch = updateConfig.mock.calls[0][0];
    expect(patch.image_mode).toBe('describe');
  });

  it('keeps the saved resource import mode in the patch', async () => {
    getConfig.mockResolvedValue(makeConfig({ import_asset_mode: 'absolute' }));
    await renderDialog();
    await clickSave();

    expect(updateConfig.mock.calls[0][0].import_asset_mode).toBe('absolute');
  });

  it('renders the saved English reading as the selected segment', async () => {
    getConfig.mockResolvedValue(makeConfig({ english_reading: 'narrated' }));
    await renderDialog();
    await openSection('reading');

    expect(activeSegment('english_reading', ['auto', 'native', 'narrated'])).toBe(
      'narrated',
    );
  });

  it('submits the picked English reading in the config patch', async () => {
    await renderDialog();
    await openSection('reading');

    const segment = document.querySelector<HTMLInputElement>(
      'input[name="english_reading"][value="native"]',
    );
    expect(segment, 'English reading segment rendered').toBeTruthy();
    await act(async () => {
      segment!.click();
      await Promise.resolve();
    });
    await clickSave();

    expect(updateConfig.mock.calls[0][0].english_reading).toBe('native');
  });

  it('keeps the saved English reading in the patch when untouched', async () => {
    await renderDialog();
    await clickSave();

    expect(updateConfig.mock.calls[0][0].english_reading).toBe('auto');
  });

  it('explains the fallback when the engine cannot read English natively', async () => {
    // The default fixture engine (silero_native) has no native Latin reading.
    getConfig.mockResolvedValue(makeConfig({ english_reading: 'native' }));
    await renderDialog();
    await openSection('reading');

    expect(document.body.textContent ?? '').toContain(
      'Этот движок не читает английский нативно',
    );
    // The preference is engine-independent: it stays selectable and saved.
    await clickSave();
    expect(updateConfig.mock.calls[0][0].english_reading).toBe('native');
  });

  it('shows no fallback hint for an engine that reads English natively', async () => {
    getConfig.mockResolvedValue(
      makeConfig({ engine: 'teratts', english_reading: 'native' }),
    );
    getAvailableEngines.mockResolvedValue(terattsAvailable());
    await renderDialog();

    expect(document.body.textContent ?? '').not.toContain(
      'Этот движок не читает английский нативно',
    );
  });

  it('updates the fallback hint when the engine changes before saving', async () => {
    getConfig.mockResolvedValue(
      makeConfig({ engine: 'teratts', english_reading: 'native' }),
    );
    getAvailableEngines.mockResolvedValue(terattsAvailable());
    await renderDialog();
    await openSection('reading');
    const hint = 'Этот движок не читает английский нативно';
    expect(document.body.textContent ?? '').not.toContain(hint);

    // Pick an engine without native Latin reading in the selector: the hint
    // follows the form value, not the persisted config.
    await openSection('engine');
    const engineInput = document.querySelector<HTMLInputElement>(
      'input[value="TeraTTSv2"]',
    );
    expect(engineInput, 'engine selector rendered').toBeTruthy();
    await act(async () => {
      engineInput!.click();
      await Promise.resolve();
    });
    const nativeOption = [
      ...document.querySelectorAll<HTMLElement>('[role="option"]'),
    ].find((option) => option.textContent === 'Silero (нативный)');
    expect(nativeOption, 'Silero Native option rendered').toBeTruthy();
    await act(async () => {
      nativeOption!.click();
      await Promise.resolve();
    });

    await openSection('reading');
    expect(document.body.textContent ?? '').toContain(hint);
    expect(updateConfig).not.toHaveBeenCalled();
  });

  it('submits hide_to_tray_on_close when the toggle is enabled', async () => {
    await renderDialog();
    await openSection('interface');

    const traySwitch = [
      ...document.querySelectorAll<HTMLInputElement>('input[type="checkbox"]'),
    ].find((input) =>
      input.closest('label')?.textContent?.includes('Сворачивать в трей'),
    );
    expect(traySwitch, 'tray-on-close switch rendered').toBeTruthy();
    // Factory default is off: closing the window quits.
    expect(traySwitch!.checked).toBe(false);

    await act(async () => {
      traySwitch!.click();
      await Promise.resolve();
    });
    await clickSave();

    expect(updateConfig.mock.calls[0][0].hide_to_tray_on_close).toBe(true);
  });

  it('submits media_keys_enabled when the headset toggle is unchecked', async () => {
    await renderDialog();
    await openSection('interface');

    const mediaSwitch = [
      ...document.querySelectorAll<HTMLInputElement>('input[type="checkbox"]'),
    ].find((input) =>
      input.closest('label')?.textContent?.includes('Управление воспроизведением'),
    );
    expect(mediaSwitch, 'headset media-keys switch rendered').toBeTruthy();
    expect(mediaSwitch!.checked).toBe(true);

    await act(async () => {
      mediaSwitch!.click();
      await Promise.resolve();
    });
    await clickSave();

    expect(updateConfig.mock.calls[0][0].media_keys_enabled).toBe(false);
  });

  it('submits important_entries_on_top when the important block toggle is unchecked', async () => {
    await renderDialog();
    await openSection('interface');

    const importantSwitch = [
      ...document.querySelectorAll<HTMLInputElement>('input[type="checkbox"]'),
    ].find((input) =>
      input.closest('label')?.textContent?.includes('Показывать важные записи'),
    );
    expect(importantSwitch, 'important-on-top switch rendered').toBeTruthy();
    expect(importantSwitch!.checked).toBe(true);

    await act(async () => {
      importantSwitch!.click();
      await Promise.resolve();
    });
    await clickSave();

    expect(updateConfig.mock.calls[0][0].important_entries_on_top).toBe(false);
  });

  it('does not show the Silero voice selector for TeraTTS', async () => {
    getConfig.mockResolvedValue(makeConfig({ engine: 'teratts' }));
    getAvailableEngines.mockResolvedValue(terattsAvailable());
    await renderDialog();

    const text = document.body.textContent ?? '';
    expect(text).toContain('Голос TeraTTSv2');
    expect(text).not.toContain('Голос Silero');
  });

  it('offers every voice the bundle reports and preselects the saved one', async () => {
    const voices = [
      'ru_m5',
      'ru_f1',
      'ru_f2',
      'ru_m1',
      'eng_f3',
      'eng_f4_whisper',
      'eng_f5',
      'eng_m2_whisper',
      'eng_m3',
      'eng_m4',
    ];
    getTerattsVoices.mockResolvedValue(voices);
    getConfig.mockResolvedValue(makeConfig({ engine: 'teratts', teratts_voice: 'eng_f5' }));
    getAvailableEngines.mockResolvedValue(terattsAvailable());
    await renderDialog();

    expect(await openVoiceOptions('eng_f5')).toEqual(voices);
  });

  it('keeps a saved voice the catalogue does not list and saves it unchanged', async () => {
    getTerattsVoices.mockResolvedValue(['ru_m5', 'ru_f1']);
    getConfig.mockResolvedValue(makeConfig({ engine: 'teratts', teratts_voice: 'eng_f5' }));
    getAvailableEngines.mockResolvedValue(terattsAvailable());
    await renderDialog();

    expect(await openVoiceOptions('eng_f5')).toEqual(['ru_m5', 'ru_f1', 'eng_f5']);

    await clickSave();
    expect(updateConfig.mock.calls[0][0].teratts_voice).toBe('eng_f5');
  });

  it('refreshes the voice catalogue when a bundle install finishes', async () => {
    // First install from Settings: the bundle was absent when the dialog
    // opened, so only this refresh makes the new bundle's voices selectable
    // without reopening Settings.
    await renderDialog();
    getTerattsVoices.mockClear();

    const openModels = [...document.querySelectorAll('button')].find(
      (b) => b.textContent === 'Открыть',
    );
    expect(openModels, 'model inventory button rendered').toBeTruthy();
    await act(async () => {
      openModels!.click();
      await Promise.resolve();
    });
    expect(eventHandlers.bundleDownloadFinished, 'inventory subscribed to bundle events').toBeTruthy();

    await act(async () => {
      eventHandlers.bundleDownloadFinished!({ engine: 'teratts', ok: true });
      await Promise.resolve();
    });

    expect(getTerattsVoices).toHaveBeenCalledTimes(1);
  });

  it('lists the GigaEdge voices with localized names and saves the saved one', async () => {
    getGigaEdgeVoices.mockResolvedValue(['voice_1', 'voice_2']);
    getConfig.mockResolvedValue(makeConfig({ engine: 'gigaedge', gigaedge_voice: 'voice_1' }));
    getAvailableEngines.mockResolvedValue(gigaedgeAvailable());
    await renderDialog();

    expect(document.body.textContent ?? '').toContain('Голос GigaEdge');
    expect(await openGigaEdgeVoiceOptions()).toEqual(['Женский', 'Мужской']);

    await clickSave();
    expect(updateConfig.mock.calls[0][0].gigaedge_voice).toBe('voice_1');
  });

  it('keeps a saved GigaEdge voice the bundle does not list', async () => {
    getGigaEdgeVoices.mockResolvedValue(['voice_2']);
    getConfig.mockResolvedValue(makeConfig({ engine: 'gigaedge', gigaedge_voice: 'voice_1' }));
    getAvailableEngines.mockResolvedValue(gigaedgeAvailable());
    await renderDialog();

    // The stored voice stays selectable next to the bundle's own list.
    expect(await openGigaEdgeVoiceOptions()).toEqual(['Мужской', 'Женский']);
  });

  it('keeps the GigaEdge voice when the engine switches to Silero Native', async () => {
    getGigaEdgeVoices.mockResolvedValue(['voice_1', 'voice_2']);
    getConfig.mockResolvedValue(
      makeConfig({ engine: 'gigaedge', gigaedge_voice: 'voice_1' }),
    );
    getAvailableEngines.mockResolvedValue(gigaedgeAvailable());
    await renderDialog();

    const engineInput = document.querySelector<HTMLInputElement>(
      'input[value="gigaedge"]',
    );
    expect(engineInput, 'GigaEdge engine selected').toBeTruthy();
    await act(async () => {
      engineInput!.click();
      await Promise.resolve();
    });
    const nativeOption = [
      ...document.querySelectorAll<HTMLElement>('[role="option"]'),
    ].find((option) => option.textContent === 'Silero (нативный)');
    expect(nativeOption, 'Silero Native option rendered').toBeTruthy();
    await act(async () => {
      nativeOption!.click();
      await Promise.resolve();
    });

    await clickSave();
    expect(updateConfig.mock.calls[0][0].engine).toBe('silero_native');
    // Switching away must not reset the engine-specific voice.
    expect(updateConfig.mock.calls[0][0].gigaedge_voice).toBe('voice_1');
  });

  it('leaves bundle downloads to the models dialog', async () => {
    getConfig.mockResolvedValue(makeConfig({ engine: 'teratts' }));
    getAvailableEngines.mockResolvedValue({
      ...gigaedgeAvailable(),
      gigaedge: {
        available: false,
        reason: { code: 'gigaedge.bundle_missing' },
        reads_latin_natively: false,
      },
    });
    await renderDialog();

    expect(document.querySelector('[data-bundle-download]')).toBeNull();
    expect(document.querySelector('[data-bundle-progress]')).toBeNull();
    const text = document.body.textContent ?? '';
    expect(text).not.toContain('Бандл моделей GigaEdge не скачан');
    expect(text).not.toContain('Скачать модели GigaEdge');
    expect(text).toContain('Модели и голоса');
    const openModels = Array.from(document.querySelectorAll('button')).find(
      (b) => b.textContent?.trim() === 'Открыть',
    );
    expect(openModels?.disabled, 'models entry point stays available').toBe(false);

    const engineInput = document.querySelector<HTMLInputElement>('input[value="TeraTTSv2"]');
    expect(engineInput, 'engine selector rendered').toBeTruthy();
    await act(async () => {
      engineInput!.click();
      await Promise.resolve();
    });
    const gigaOption = Array.from(document.querySelectorAll('[role=option]')).find(
      (option) => option.textContent === 'GigaEdge',
    );
    expect(gigaOption?.getAttribute('data-combobox-disabled'), 'unavailable engine stays disabled').toBe('true');
    expect(downloadGigaEdgeBundle).not.toHaveBeenCalled();
  });

  it('shows the stored tray setting when the save is rejected', async () => {
    // The backend rolls the setting back when the tray icon cannot be
    // created: the switch must show the stored (off) state, not the rejected
    // one.
    updateConfig.mockRejectedValueOnce({
      type: 'config_error',
      code: 'config.tray_unavailable',
    });
    await renderDialog();
    await openSection('interface');

    const traySwitch = [
      ...document.querySelectorAll<HTMLInputElement>('input[type="checkbox"]'),
    ].find((input) =>
      input.closest('label')?.textContent?.includes('Сворачивать в трей'),
    );
    expect(traySwitch, 'tray-on-close switch rendered').toBeTruthy();

    await act(async () => {
      traySwitch!.click();
      await Promise.resolve();
    });
    await clickSave();

    await act(async () => {
      await Promise.resolve();
    });
    expect(traySwitch!.checked).toBe(false);
  });
  it('renders the saved reading width and scale', async () => {
    getConfig.mockResolvedValue(
      makeConfig({ reading_width: 'wide', reading_scale: 150 }),
    );
    await renderDialog();
    await openSection('reading');

    expect(activeSegment('settings_reading_width', ['narrow', 'wide'])).toBe('wide');
    const scaleGroup = document.querySelector('[role="group"][aria-label="Масштаб чтения"]');
    expect(scaleGroup?.textContent).toContain('150 %');
  });

  it('submits the picked reading width and scale', async () => {
    await renderDialog();
    await openSection('reading');

    const wide = document.querySelector<HTMLInputElement>(
      'input[name="settings_reading_width"][value="wide"]',
    );
    expect(wide, 'reading width segment rendered').toBeTruthy();
    await act(async () => {
      wide!.click();
      await Promise.resolve();
    });

    const increase = [...document.querySelectorAll<HTMLButtonElement>('button')].find(
      (b) => b.getAttribute('aria-label') === 'Увеличить масштаб чтения',
    );
    expect(increase, 'scale increase button rendered').toBeTruthy();
    await act(async () => {
      increase!.click();
      await Promise.resolve();
    });
    await clickSave();

    const patch = updateConfig.mock.calls[0][0];
    expect(patch.reading_width).toBe('wide');
    expect(patch.reading_scale).toBe(125);
  });

  it('keeps the saved reading typography in the patch when untouched', async () => {
    getConfig.mockResolvedValue(
      makeConfig({ reading_width: 'wide', reading_scale: 150 }),
    );
    await renderDialog();
    await clickSave();

    const patch = updateConfig.mock.calls[0][0];
    expect(patch.reading_width).toBe('wide');
    expect(patch.reading_scale).toBe(150);
  });

  it('reset re-coerces an unavailable factory default engine', async () => {
    // First-run prompt declined: the persisted TeraTTS engine and the factory
    // default have no bundle, so Settings shows the next available engine and
    // keeps the engine out of the patch.
    getConfig.mockResolvedValue(makeConfig({ engine: 'teratts' }));
    getAvailableEngines.mockResolvedValue({
      silero: { available: false, reason: null, reads_latin_natively: false },
      silero_native: {
        available: false,
        reason: { code: 'native.bundle_missing' },
        reads_latin_natively: false,
      },
      teratts: {
        available: false,
        reason: { code: 'teratts.bundle_missing' },
        reads_latin_natively: true,
      },
      gigaedge: { available: true, reason: null, reads_latin_natively: false },
    });
    await renderDialog();

    await clickSave();
    expect(updateConfig.mock.calls[0][0]).not.toHaveProperty('engine');

    const reset = [...document.querySelectorAll('button')].find(
      (button) => button.textContent?.trim() === 'Сбросить',
    );
    expect(reset, 'reset button rendered').toBeTruthy();
    await act(async () => {
      reset!.click();
      await Promise.resolve();
    });

    // Reset must run the factory default through the same availability
    // coercion: the form still shows GigaEdge and the next save neither fails
    // nor overwrites the persisted TeraTTS choice.
    expect(document.body.textContent ?? '').toContain('Голос GigaEdge');
    expect(document.body.textContent ?? '').not.toContain('Голос TeraTTSv2');
    expect(document.body.textContent ?? '').toContain(
      'Сохранённый движок недоступен — выбран движок по умолчанию; скачайте модель в «Моделях и голосах».',
    );

    await clickSave();
    expect(updateConfig).toHaveBeenCalledTimes(2);
    expect(updateConfig.mock.calls[1][0]).not.toHaveProperty('engine');
  });
  it('stays unloaded when the config load fails', async () => {
    getConfig.mockRejectedValueOnce(new Error('ipc failed'));

    await renderDialog();
    await vi.waitFor(() => expect(showNotification).toHaveBeenCalled());

    expect(
      document.querySelector('[data-settings-loaded]')?.getAttribute('data-settings-loaded'),
    ).toBe('false');
  });

  it('ignores a stale load after the dialog is reopened', async () => {
    let resolveStale: (value: UIConfig) => void = () => {};
    let resolveFresh: (value: UIConfig) => void = () => {};
    const stale = new Promise<UIConfig>((resolve) => {
      resolveStale = resolve;
    });
    const fresh = new Promise<UIConfig>((resolve) => {
      resolveFresh = resolve;
    });
    getConfig.mockReturnValueOnce(stale).mockReturnValueOnce(fresh);

    await renderDialog();
    const loaded = () =>
      document.querySelector('[data-settings-loaded]')?.getAttribute('data-settings-loaded');
    expect(loaded()).toBe('false');

    await act(async () => {
      root!.render(
        <MantineProvider>
          <SettingsModal opened={false} onClose={() => {}} />
        </MantineProvider>,
      );
      await Promise.resolve();
    });
    await act(async () => {
      root!.render(
        <MantineProvider>
          <SettingsModal opened onClose={() => {}} />
        </MantineProvider>,
      );
      await Promise.resolve();
    });
    expect(loaded()).toBe('false');

    await act(async () => {
      resolveStale(makeConfig());
      await Promise.resolve();
    });
    expect(loaded()).toBe('false');

    await act(async () => {
      resolveFresh(makeConfig());
      await Promise.resolve();
    });
    await vi.waitFor(() => expect(loaded()).toBe('true'));
  });
});

describe('SettingsModal accentuation row', () => {
  let container: HTMLElement | null = null;
  let root: Root | null = null;

  beforeEach(() => {
    getConfig.mockResolvedValue(makeConfig());
    getTerattsVoices.mockResolvedValue([]);
    getGigaEdgeVoices.mockResolvedValue([]);
    getAvailableEngines.mockResolvedValue({
      silero: { available: false, reason: null, reads_latin_natively: false },
      silero_native: { available: true, reason: null, reads_latin_natively: false },
      teratts: { available: true, reason: null, reads_latin_natively: true },
      gigaedge: { available: true, reason: null, reads_latin_natively: false },
    });
  });

  afterEach(() => {
    act(() => root?.unmount());
    container?.remove();
    container = null;
    root = null;
    vi.clearAllMocks();
  });

  const renderDialog = async () => {
    const el = document.createElement('div');
    document.body.appendChild(el);
    container = el;
    const r = createRoot(el);
    root = r;
    await act(async () => {
      r.render(
        <MantineProvider>
          <SettingsModal opened onClose={() => {}} />
        </MantineProvider>,
      );
      await Promise.resolve();
    });
  };

  const mode = () =>
    document.querySelector('[data-accent-mode]')?.textContent?.trim() ?? '';

  it('shows the neural mode when the component is installed', async () => {
    getAccentStatus.mockResolvedValue({
      installed: true,
      variant: 'int8',
      bytes: 138 * 1024 * 1024,
    });
    await renderDialog();
    await vi.waitFor(() => expect(mode()).toBe('нейросеть'));
  });

  it('shows the dictionary mode when the component is missing', async () => {
    getAccentStatus.mockResolvedValue({ installed: false, variant: null, bytes: 0 });
    await renderDialog();
    await vi.waitFor(() => expect(mode()).toBe('словарь'));
    expect(
      document.querySelector('[data-settings-field="accent"]')?.textContent,
    ).toBe('Акцентуация: словарь');
  });

  it('reports a failed probe instead of claiming the dictionary mode', async () => {
    getAccentStatus.mockRejectedValue(new Error('ipc failed'));
    await renderDialog();
    await vi.waitFor(() => expect(mode()).toBe('не удалось проверить'));
  });
});
