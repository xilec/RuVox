// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { MantineProvider } from '@mantine/core';
import { ModalsProvider } from '@mantine/modals';
import { Notifications } from '@mantine/notifications';
import type { UIConfig, UnreadableCharacter } from '../lib/tauri';

/** Command/event stubs shared with the `../lib/tauri` mock below. The proxy
 *  materializes a resolving stub for any command the mounted tree calls, so
 *  the test only spells out the handful whose results or calls it asserts
 *  on. */
const { commands, events, clipboard, showNotification, writeText } = vi.hoisted(() => ({
  commands: {} as Record<string, ReturnType<typeof vi.fn>>,
  events: {} as Record<string, ReturnType<typeof vi.fn>>,
  clipboard: { readText: vi.fn() },
  showNotification: vi.fn(),
  writeText: vi.fn(),
}));

vi.mock('../lib/tauri', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../lib/tauri')>();
  const lazy = (
    target: Record<string, unknown>,
    fallback: () => unknown,
  ): Record<string, unknown> =>
    new Proxy(target, {
      get(obj, prop) {
        if (typeof prop !== 'string') return undefined;
        if (!(prop in obj)) obj[prop] = vi.fn().mockImplementation(fallback);
        return obj[prop];
      },
    });
  return {
    ...actual,
    commands: lazy(commands, () => Promise.resolve(undefined)),
    events: lazy(events, () => Promise.resolve(() => {})),
  };
});

vi.mock('@mantine/notifications', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@mantine/notifications')>();
  return { ...actual, notifications: { show: showNotification } };
});

vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: () => ({
    onDragDropEvent: vi.fn().mockResolvedValue(() => {}),
  }),
}));

// The gated flow (Ctrl+Shift+V) reads the clipboard through the Tauri plugin.
vi.mock('@tauri-apps/plugin-clipboard-manager', () => ({
  readText: clipboard.readText,
  writeText,
}));

vi.mock('../lib/mermaid', () => ({
  renderMermaidIn: vi.fn().mockResolvedValue(undefined),
}));

vi.mock('../lib/viewerCopy', () => ({
  copyLinkAddress: vi.fn(),
  copySelection: vi.fn(),
  copyImageAddress: vi.fn(),
  copyImageBitmap: vi.fn(),
}));

import { AppShell } from './AppShell';

const CONFIG: UIConfig = {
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
  engine: 'teratts',
  teratts_voice: 'ru_m5',
  gigaedge_voice: 'voice_2',
};

const PLAIN_TEXT = 'Вызови getUserData через API';
const UNREADABLE: UnreadableCharacter = {
  character: '|',
  codepoint: 124,
  char_index: 12,
  source_line: 3,
  source_column: 5,
  source_snippet: 'фит|квалити',
  engine: 'teratts',
};

/** A paste event carrying both clipboard flavors, dispatched on a body
 *  element: jsdom gives a window-dispatched event a `Window` target, which
 *  the handler's `instanceof Element` guard rejects. jsdom has no
 *  ClipboardEvent/DataTransfer either, so a plain Event with a
 *  `clipboardData` property stands in for the real one. */
function dispatchPaste(html: string, plain: string): void {
  const event = new Event('paste', { bubbles: true, cancelable: true });
  Object.defineProperty(event, 'clipboardData', {
    value: {
      getData: (type: string) =>
        type === 'text/html' ? html : type === 'text/plain' ? plain : '',
    },
  });
  const target = document.createElement('div');
  document.body.appendChild(target);
  act(() => {
    target.dispatchEvent(event);
  });
  target.remove();
}

/** Ctrl+Shift+V on the document. `usePhysicalKeys` matches `event.code`, so
 *  the synthetic event carries the physical key code, not the layout key. */
function pressShiftPaste(): void {
  act(() => {
    document.documentElement.dispatchEvent(
      new KeyboardEvent('keydown', {
        key: 'v',
        code: 'KeyV',
        ctrlKey: true,
        shiftKey: true,
        bubbles: true,
        cancelable: true,
      }),
    );
  });
}

function previewDialogOpen(): boolean {
  return [...document.body.querySelectorAll('*')].some(
    (element) => element.textContent?.includes('Предпросмотр нормализации') === true,
  );
}

describe('paste validation', () => {
  let host: HTMLDivElement;
  let root: Root;
  beforeEach(() => {
    for (const key of Object.keys(commands)) delete commands[key];
    for (const key of Object.keys(events)) delete events[key];
    clipboard.readText.mockReset().mockResolvedValue(PLAIN_TEXT);
    showNotification.mockReset();
    writeText.mockReset().mockResolvedValue(undefined);
    // jsdom has no navigator.clipboard; runAddFlow probes it best-effort and
    // falls through to the plugin read, so the stub only has to exist.
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { read: () => Promise.resolve([]) },
    });
    commands.getConfig = vi.fn().mockResolvedValue(CONFIG);
    commands.getEntries = vi.fn().mockResolvedValue([]);
    commands.getAvailableEngines = vi.fn().mockResolvedValue({
      silero: { available: true, reason: null },
      silero_native: { available: true, reason: null },
      teratts: { available: true, reason: null },
      gigaedge: { available: true, reason: null },
    });
    commands.getAccentStatus = vi.fn().mockResolvedValue({ installed: false, variant: null, bytes: 0 });
    commands.getTerattsVoices = vi.fn().mockResolvedValue([]);
    commands.getGigaEdgeVoices = vi.fn().mockResolvedValue([]);
    commands.getDictionaries = vi.fn().mockResolvedValue([]);
    commands.getTimestamps = vi.fn().mockResolvedValue([]);
    commands.setEntryDisplayMode = vi.fn().mockResolvedValue(undefined);
    commands.pausePlayback = vi.fn().mockResolvedValue(undefined);
    commands.stopPlayback = vi.fn().mockResolvedValue(undefined);
    commands.playEntry = vi.fn().mockResolvedValue(undefined);

    host = document.createElement('div');
    document.body.appendChild(host);
    root = createRoot(host);
  });

  /** Mount the shell and let the config load settle. */
  async function mountShell(): Promise<void> {
    await act(async () => {
      root.render(
        <MantineProvider>
          <ModalsProvider>
            <AppShell />
          </ModalsProvider>
          <Notifications />
        </MantineProvider>,
      );
      // Flush the mount-time config load so the gated flow sees the gate.
      await Promise.resolve();
    });
  }

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
    document.body.innerHTML = '';
  });

  it('adds the entry when the engine reads the pasted text', async () => {
    await mountShell();
    commands.previewNormalize = vi
      .fn()
      .mockResolvedValue({ normalized: PLAIN_TEXT, unreadable: null });
    commands.addTextEntry = vi.fn().mockResolvedValue('entry-1');

    await act(async () => {
      dispatchPaste('', PLAIN_TEXT);
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(commands.previewNormalize).toHaveBeenCalledWith(PLAIN_TEXT);
    expect(commands.addTextEntry).toHaveBeenCalledWith(
      PLAIN_TEXT,
      true,
      'plain',
      undefined,
      'clipboard',
      undefined,
    );
    expect(previewDialogOpen()).toBe(false);
  });

  it('blocks the entry and opens the error modal when the engine cannot read the pasted text', async () => {
    await mountShell();
    commands.previewNormalize = vi
      .fn()
      .mockResolvedValue({ normalized: 'фит квалити', unreadable: UNREADABLE });
    commands.addTextEntry = vi.fn().mockResolvedValue('entry-1');

    await act(async () => {
      dispatchPaste('', 'фит|квалити');
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });

    // The refusal is a modal with the dialog's own card, not a toast.
    const card = document.body.querySelector('[data-testid="preview-unreadable"]');
    expect(card, 'paste-error card rendered').toBeTruthy();
    expect(card?.textContent).toContain('Символ «|» (U+007C) движок не прочитает. Строка 3, колонка 5.');
    expect(card?.textContent).toContain('фит|квалити');
    expect(showNotification).not.toHaveBeenCalled();
    expect(commands.addTextEntry).not.toHaveBeenCalled();
    expect(previewDialogOpen()).toBe(false);
  });

  it('closes the error modal on Escape', async () => {
    await mountShell();
    commands.previewNormalize = vi
      .fn()
      .mockResolvedValue({ normalized: 'фит квалити', unreadable: UNREADABLE });
    commands.addTextEntry = vi.fn().mockResolvedValue('entry-1');

    await act(async () => {
      dispatchPaste('', 'фит|квалити');
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(
      document.body.querySelector('[data-testid="preview-unreadable"]'),
      'modal opened',
    ).toBeTruthy();

    act(() => {
      document.body.dispatchEvent(
        new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }),
      );
    });

    expect(
      document.body.querySelector('[data-testid="preview-unreadable"]'),
      'modal closed by Escape',
    ).toBeNull();
    expect(commands.addTextEntry).not.toHaveBeenCalled();
  });

  it('copies the bug prompt from the error modal', async () => {
    await mountShell();
    commands.previewNormalize = vi
      .fn()
      .mockResolvedValue({ normalized: 'фит квалити', unreadable: UNREADABLE });
    commands.addTextEntry = vi.fn().mockResolvedValue('entry-1');
    commands.savePreviewSource = vi
      .fn()
      .mockResolvedValue('/tmp/bug-reports/2026-12-24T00-00-00.txt');

    await act(async () => {
      dispatchPaste('', 'фит|квалити');
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });

    const copyButton = [...document.querySelectorAll('button')].find(
      (button) => button.textContent === 'Скопировать промпт ошибки',
    );
    expect(copyButton, 'copy button in the modal').toBeTruthy();
    act(() => copyButton!.click());
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(commands.savePreviewSource).toHaveBeenCalledWith('фит|квалити');
    expect(writeText).toHaveBeenCalled();
    expect(commands.addTextEntry).not.toHaveBeenCalled();
  });

  it('ingests an HTML flavor through extraction and records the html format', async () => {
    await mountShell();
    commands.previewNormalize = vi
      .fn()
      .mockResolvedValue({ normalized: 'Вызови API', unreadable: null });
    commands.addTextEntry = vi.fn().mockResolvedValue('entry-1');

    await act(async () => {
      dispatchPaste('<p>Вызови <b>API</b></p>', 'Вызови API');
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });

    // The probe runs on the extracted text, not the raw markup.
    expect(commands.previewNormalize).toHaveBeenCalledWith('Вызови API');
    expect(commands.addTextEntry).toHaveBeenCalledWith(
      'Вызови API',
      true,
      'html',
      '<p>Вызови <b>API</b></p>',
      'clipboard',
      undefined,
    );
  });

  it('falls back to the plain flavor when the markup yields no readable text', async () => {
    await mountShell();
    commands.previewNormalize = vi
      .fn()
      .mockResolvedValue({ normalized: 'Вызови API', unreadable: null });
    commands.addTextEntry = vi.fn().mockResolvedValue('entry-1');

    await act(async () => {
      dispatchPaste('<nav>меню</nav>', 'Вызови API');
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(commands.previewNormalize).toHaveBeenCalledWith('Вызови API');
    expect(commands.addTextEntry).toHaveBeenCalledWith(
      'Вызови API',
      true,
      'plain',
      undefined,
      'clipboard',
      undefined,
    );
  });

  it('surfaces the error and adds nothing when the probe itself fails', async () => {
    await mountShell();
    commands.previewNormalize = vi.fn().mockRejectedValue(new Error('pipeline down'));
    commands.addTextEntry = vi.fn().mockResolvedValue('entry-1');

    await act(async () => {
      dispatchPaste('', PLAIN_TEXT);
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(showNotification).toHaveBeenCalledWith(
      expect.objectContaining({ color: 'red', message: 'pipeline down' }),
    );
    expect(commands.addTextEntry).not.toHaveBeenCalled();
  });

  it('stays silent on an empty paste', async () => {
    await mountShell();
    commands.previewNormalize = vi
      .fn()
      .mockResolvedValue({ normalized: '', unreadable: null });
    commands.addTextEntry = vi.fn().mockResolvedValue('entry-1');

    await act(async () => {
      dispatchPaste('', '   ');
      await Promise.resolve();
    });

    expect(commands.previewNormalize).not.toHaveBeenCalled();
    expect(commands.addTextEntry).not.toHaveBeenCalled();
    expect(showNotification).not.toHaveBeenCalled();
  });

  it('opens the preview dialog on Ctrl+Shift+V while the gate is on', async () => {
    await mountShell();
    commands.previewNormalize = vi
      .fn()
      .mockResolvedValue({ normalized: PLAIN_TEXT, unreadable: null });
    commands.addTextEntry = vi.fn().mockResolvedValue('entry-1');

    await act(async () => {
      pressShiftPaste();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(previewDialogOpen()).toBe(true);
    expect(commands.addTextEntry).not.toHaveBeenCalled();
  });

  it('ingests directly on Ctrl+Shift+V while the gate is off', async () => {
    // The gate is read once per mount, so the off-gate variant has to set
    // the config before the shell mounts.
    commands.getConfig = vi
      .fn()
      .mockResolvedValue({ ...CONFIG, preview_dialog_enabled: false });
    commands.previewNormalize = vi
      .fn()
      .mockResolvedValue({ normalized: PLAIN_TEXT, unreadable: null });
    commands.addTextEntry = vi.fn().mockResolvedValue('entry-1');

    await mountShell();

    await act(async () => {
      pressShiftPaste();
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(commands.addTextEntry).toHaveBeenCalled();
    expect(previewDialogOpen()).toBe(false);
  });
});
