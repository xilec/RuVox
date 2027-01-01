// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { MantineProvider } from '@mantine/core';
import { ModalsProvider } from '@mantine/modals';
import type { TextEntry } from '../lib/tauri';
import { makeTextEntry } from '../test/factories';

const {
  getEntries,
  setEntryImportant,
  playEntry,
  showNotification,
} = vi.hoisted(() => ({
  getEntries: vi.fn(),
  setEntryImportant: vi.fn().mockResolvedValue(undefined),
  playEntry: vi.fn().mockResolvedValue(undefined),
  showNotification: vi.fn(),
}));

vi.mock('@mantine/notifications', () => ({
  notifications: { show: showNotification },
}));

vi.mock('../lib/tauri', () => ({
  commands: {
    getEntries,
    setEntryImportant,
    cancelSynthesis: vi.fn().mockResolvedValue(undefined),
    playEntry,
    regenerateEntry: vi.fn().mockResolvedValue(undefined),
    deleteEntry: vi.fn().mockResolvedValue(undefined),
    pickExportAudioPath: vi.fn().mockResolvedValue(null),
    exportAudio: vi.fn().mockResolvedValue(undefined),
  },
  events: {
    entryUpdated: vi.fn().mockResolvedValue(() => {}),
    entryRemoved: vi.fn().mockResolvedValue(() => {}),
    synthesisProgress: vi.fn().mockResolvedValue(() => {}),
    playbackStarted: vi.fn().mockResolvedValue(() => {}),
    playbackStopped: vi.fn().mockResolvedValue(() => {}),
    playbackFinished: vi.fn().mockResolvedValue(() => {}),
  },
}));

import { QueueList } from './QueueList';
import { useLocaleStore } from '../stores/locale';
import { useSearchQuery } from '../stores/searchQuery';

function entry(overrides: Partial<TextEntry>): TextEntry {
  return makeTextEntry({
    title: 'Запись',
    created_at: '2026-07-27T00:00:00',
    ...overrides,
  });
}

describe('QueueList important entries', () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    useLocaleStore.setState({ locale: 'ru' });
    host = document.createElement('div');
    document.body.appendChild(host);
    root = createRoot(host);
    getEntries.mockReset();
    setEntryImportant.mockClear();
    playEntry.mockClear();
    setEntryImportant.mockResolvedValue(undefined);
    showNotification.mockClear();
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
    useSearchQuery.setState({ query: '' });
  });

  async function renderList(
    entries: TextEntry[],
    importantOnTop = true,
  ): Promise<void> {
    getEntries.mockResolvedValue(entries.map((e) => ({ ...e })));
    await act(async () => {
      root.render(
        <MantineProvider>
          <ModalsProvider>
            <QueueList
              onRegenerate={() => {}}
              importantOnTop={importantOnTop}
            />
          </ModalsProvider>
        </MantineProvider>,
      );
      await Promise.resolve();
    });
  }

  function star(id: string): HTMLButtonElement {
    const el = host.querySelector<HTMLButtonElement>(
      `[data-entry-id="${id}"] [data-entry-important]`,
    );
    if (!el) throw new Error(`star for ${id} not found`);
    return el;
  }

  it('marks the card star with the important flag state', async () => {
    await renderList([
      entry({ id: 'a', title: 'Обычная', important: false }),
      entry({ id: 'b', title: 'Важная', important: true }),
    ]);

    expect(star('a').getAttribute('data-entry-important')).toBe('false');
    expect(star('b').getAttribute('data-entry-important')).toBe('true');
    expect(star('a').getAttribute('aria-pressed')).toBe('false');
    expect(star('b').getAttribute('aria-pressed')).toBe('true');
  });

  it('clicking the star calls setEntryImportant without selecting or playing', async () => {
    await renderList([entry({ id: 'a', title: 'Обычная' })]);

    await act(async () => {
      star('a').dispatchEvent(new MouseEvent('click', { bubbles: true }));
      await Promise.resolve();
    });

    expect(setEntryImportant).toHaveBeenCalledWith('a', true);
    expect(playEntry).not.toHaveBeenCalled();
  });

  it('shows the important block with a divider and duplicates the entries', async () => {
    await renderList([
      entry({ id: 'a', title: 'Обычная', important: false }),
      entry({ id: 'b', title: 'Важная', important: true }),
    ]);

    const block = host.querySelector('[data-important-block]');
    expect(block).not.toBeNull();
    expect(block?.textContent).toContain('Важное');
    expect(host.querySelector('[data-important-divider]')).not.toBeNull();
    // Important entry is duplicated: once in the top block and once in the list.
    expect(host.querySelectorAll('[data-entry-id="b"]').length).toBe(2);
    expect(host.querySelectorAll('[data-entry-id="a"]').length).toBe(1);
  });

  it('omits the block and divider when importantOnTop is false', async () => {
    await renderList(
      [
        entry({ id: 'a', title: 'Обычная' }),
        entry({ id: 'b', title: 'Важная', important: true }),
      ],
      false,
    );

    expect(host.querySelector('[data-important-block]')).toBeNull();
    expect(host.querySelector('[data-important-divider]')).toBeNull();
    expect(host.querySelectorAll('[data-entry-id="b"]').length).toBe(1);
  });

  it('toggles the important flag from the context menu', async () => {
    await renderList([entry({ id: 'a', title: 'Обычная' })]);

    const item = host.querySelector('[data-entry-id="a"]');
    act(() => {
      item!.dispatchEvent(
        new MouseEvent('contextmenu', {
          bubbles: true,
          cancelable: true,
          clientX: 10,
          clientY: 10,
        }),
      );
    });
    await vi.waitFor(() => {
      expect(document.querySelectorAll('[role="menuitem"]').length).toBeGreaterThan(0);
    });

    const menuItem = Array.from(
      document.querySelectorAll<HTMLElement>('[role="menuitem"]'),
    ).find((e) => e.textContent === 'Пометить как важное');
    expect(menuItem).toBeDefined();
    act(() => {
      menuItem!.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    });

    expect(setEntryImportant).toHaveBeenCalledWith('a', true);
  });

  it('shows the unmark label for an important entry in the context menu', async () => {
    await renderList([entry({ id: 'a', title: 'Важная', important: true })]);

    const item = host.querySelector('[data-entry-id="a"]');
    act(() => {
      item!.dispatchEvent(
        new MouseEvent('contextmenu', {
          bubbles: true,
          cancelable: true,
          clientX: 10,
          clientY: 10,
        }),
      );
    });
    await vi.waitFor(() => {
      expect(document.querySelectorAll('[role="menuitem"]').length).toBeGreaterThan(0);
    });

    const labels = Array.from(
      document.querySelectorAll<HTMLElement>('[role="menuitem"]'),
    ).map((e) => e.textContent);
    expect(labels).toContain('Снять пометку важного');
  });

  it('shows an error notification when setEntryImportant rejects', async () => {
    setEntryImportant.mockRejectedValueOnce({
      type: 'not_found',
      code: 'entry.not_found',
      params: ['a'],
    });
    await renderList([entry({ id: 'a', title: 'Обычная' })]);

    await act(async () => {
      star('a').dispatchEvent(new MouseEvent('click', { bubbles: true }));
      await Promise.resolve();
    });

    expect(showNotification).toHaveBeenCalledWith(
      expect.objectContaining({ color: 'red' }),
    );
  });

  it('renders the star for pending and processing entries', async () => {
    await renderList([
      entry({ id: 'p', title: 'В очереди', status: 'pending' }),
      entry({ id: 'r', title: 'Обработка', status: 'processing' }),
    ]);

    expect(star('p')).toBeTruthy();
    expect(star('r')).toBeTruthy();
    await act(async () => {
      star('p').dispatchEvent(new MouseEvent('click', { bubbles: true }));
      await Promise.resolve();
    });
    expect(setEntryImportant).toHaveBeenCalledWith('p', true);
  });

  it('filters the important block with the search query', async () => {
    useSearchQuery.setState({ query: 'важная' });
    await renderList([
      entry({ id: 'a', title: 'Обычная', important: false }),
      entry({ id: 'b', title: 'Важная', important: true }),
    ]);

    const block = host.querySelector('[data-important-block]');
    expect(block).not.toBeNull();
    expect(block?.querySelectorAll('[data-entry-id="b"]').length).toBe(1);
    expect(host.textContent).not.toContain('Обычная');
  });

  it('keeps the arrow-key focus on the main list copy of an important entry', async () => {
    if (typeof CSS.escape !== 'function') {
      (CSS as unknown as { escape: (value: string) => string }).escape = (
        value: string,
      ) => value.replace(/["\\]/g, '\\$&');
    }
    await renderList([
      entry({ id: 'a', title: 'Первая', created_at: '2026-07-27T00:00:03' }),
      entry({
        id: 'b',
        title: 'Важная',
        important: true,
        created_at: '2026-07-27T00:00:02',
      }),
      entry({ id: 'c', title: 'Третья', created_at: '2026-07-27T00:00:01' }),
    ]);
    const first = host.querySelector<HTMLElement>('[data-entry-id="a"]')!;
    act(() => {
      first.click();
    });
    first.focus();
    expect(document.activeElement).toBe(first);
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown' }));
    });

    const focused = document.activeElement as HTMLElement;
    expect(focused.getAttribute('data-entry-id')).toBe('b');
    expect(focused.getAttribute('data-entry-copy')).toBeNull();
  });
});
