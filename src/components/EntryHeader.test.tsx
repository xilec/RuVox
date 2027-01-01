// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { MantineProvider } from '@mantine/core';
import type { TextEntry } from '../lib/tauri';
import { makeGenerationParams, makeTextEntry } from '../test/factories';

const { setEntryTitle, setEntryNote, showNotification } = vi.hoisted(() => ({
  setEntryTitle: vi.fn().mockResolvedValue(undefined),
  setEntryNote: vi.fn().mockResolvedValue(undefined),
  showNotification: vi.fn(),
}));

vi.mock('@mantine/notifications', () => ({
  notifications: { show: showNotification },
}));

vi.mock('../lib/tauri', () => ({
  commands: { setEntryTitle, setEntryNote },
}));

import { EntryHeader } from './EntryHeader';
import { useLocaleStore } from '../stores/locale';

const GENERATION = makeGenerationParams({
  code_block_mode: 'brief',
  audio_bytes: 1024,
});

function makeEntry(overrides: Partial<TextEntry> = {}): TextEntry {
  return makeTextEntry({
    original_text: '## Установка\n\nТекст записи',
    format: 'markdown',
    title: 'Тёмная сторона инлайнинга',
    note: 'вернуться к бенчмаркам Wasm',
    created_at: '2026-11-02T07:03:00',
    audio_generated_at: '2026-11-02T07:04:00',
    audio_path: 'entry-1.opus',
    duration_sec: 42,
    generation_count: 1,
    generation: GENERATION,
    ...overrides,
  });
}

describe('EntryHeader', () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    useLocaleStore.setState({ locale: 'ru' });
    host = document.createElement('div');
    document.body.appendChild(host);
    root = createRoot(host);
    setEntryTitle.mockClear();
    setEntryTitle.mockResolvedValue(undefined);
    setEntryNote.mockClear();
    setEntryNote.mockResolvedValue(undefined);
    showNotification.mockClear();
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
  });

  function render(entry: TextEntry): void {
    act(() => {
      root.render(
        <MantineProvider>
          <EntryHeader key={entry.id} entry={entry} />
        </MantineProvider>,
      );
    });
  }

  function buttonByLabel(label: string): HTMLButtonElement {
    const el = [...host.querySelectorAll<HTMLButtonElement>('button')].find(
      (b) => b.getAttribute('aria-label') === label,
    );
    if (!el) throw new Error(`button ${label} not found`);
    return el;
  }

  function buttonByText(text: string): HTMLButtonElement {
    const el = [...host.querySelectorAll<HTMLButtonElement>('button')].find(
      (b) => b.textContent?.trim() === text,
    );
    if (!el) throw new Error(`button ${text} not found`);
    return el;
  }

  function typeInto(
    field: HTMLInputElement | HTMLTextAreaElement,
    value: string,
  ): void {
    const proto =
      field instanceof HTMLTextAreaElement
        ? HTMLTextAreaElement.prototype
        : HTMLInputElement.prototype;
    act(() => {
      Object.getOwnPropertyDescriptor(proto, 'value')?.set?.call(field, value);
      field.dispatchEvent(new Event('input', { bubbles: true }));
    });
  }

  function keyDown(
    field: Element,
    key: string,
    modifiers: { ctrlKey?: boolean; metaKey?: boolean } = {},
  ): void {
    act(() => {
      field.dispatchEvent(
        new KeyboardEvent('keydown', {
          key,
          bubbles: true,
          cancelable: true,
          ...modifiers,
        }),
      );
    });
  }

  /** A promise the test settles explicitly, to order two IPC responses. */
  function deferred() {
    let resolve!: () => void;
    let reject!: (reason: unknown) => void;
    const promise = new Promise<void>((res, rej) => {
      resolve = res;
      reject = rej;
    });
    return { promise, resolve, reject };
  }

  /** Dispatch React's `focusout` with an explicit `relatedTarget`, the way a
   *  browser reports a Tab move (jsdom's `focus()` does not fill it in). */
  function blurTo(field: Element, target: Element | null): void {
    act(() => {
      field.dispatchEvent(
        new FocusEvent('focusout', { bubbles: true, relatedTarget: target }),
      );
    });
  }

  function titleInput(): HTMLInputElement {
    const el = host.querySelector<HTMLInputElement>(
      'input[aria-label="Заголовок записи"]',
    );
    expect(el).not.toBeNull();
    return el!;
  }

  function noteTextarea(): HTMLTextAreaElement {
    const el = host.querySelector<HTMLTextAreaElement>(
      'textarea[aria-label="Заметка к записи"]',
    );
    expect(el).not.toBeNull();
    return el!;
  }

  function metadataChip(): HTMLButtonElement {
    const el = host.querySelector<HTMLButtonElement>('[data-header-metadata]');
    if (!el) throw new Error('metadata chip not found');
    return el;
  }

  function metadataPopover(): HTMLElement | null {
    return document.querySelector<HTMLElement>('[data-header-metadata-popover]');
  }

  it('shows a non-ready status in the metadata chip, not as a pill', () => {
    render(makeEntry({ status: 'processing' }));

    // The header stays quiet: the status lives in the metadata chip, not in a
    // solid uppercase badge next to the title.
    expect(host.querySelector('.mantine-Badge')).toBeNull();
    expect(metadataChip().textContent).toContain('Обработка');
    expect(
      metadataChip().querySelector('.mantine-Loader-root'),
    ).not.toBeNull();
  });

  it('marks an error status in red in the metadata chip', () => {
    render(makeEntry({ status: 'error' }));

    const label = [...metadataChip().querySelectorAll('span')].find(
      (el) => el.textContent === 'Ошибка',
    );
    expect(label).toBeDefined();
    expect(label?.style.color).toContain('red');
  });

  it('renders the stored title, note and engine in the metadata chip', () => {
    render(makeEntry());

    expect(host.textContent).toContain('Тёмная сторона инлайнинга');
    expect(host.textContent).toContain('вернуться к бенчмаркам Wasm');
    expect(metadataChip().textContent).toContain('Silero (нативный)');
    // «Готово» is the queue card's ready badge and is not repeated here.
    expect(host.textContent).not.toContain('Готово');
    expect(metadataChip().getAttribute('aria-label')).toBe(
      'Метаданные записи: Silero (нативный)',
    );
  });

  it('carries the non-ready status in the metadata chip accessible name', () => {
    render(makeEntry({ status: 'processing' }));

    expect(metadataChip().getAttribute('aria-label')).toBe(
      'Метаданные записи: Обработка · Silero (нативный)',
    );
  });

  it('opens the metadata popover with the date and voice', () => {
    render(makeEntry());

    expect(metadataPopover()).toBeNull();
    expect(host.textContent).not.toContain('Xenia');
    act(() => metadataChip().click());

    const popover = metadataPopover();
    expect(popover).not.toBeNull();
    expect(popover?.textContent).toContain('Добавлено');
    expect(popover?.textContent).toContain('Xenia');
    expect(popover?.textContent).toContain('Голос');
    // The date is the local rendering of the stored UTC timestamp.
    expect(popover?.textContent).toContain('2026');
    act(() => metadataChip().click());
    expect(metadataPopover()).toBeNull();
  });

  it('derives the title for legacy entries without one', () => {
    render(makeEntry({ title: null }));

    expect(host.textContent).toContain('Установка');
    // The accessible name is the displayed title, not a generic label.
    expect(buttonByLabel('Установка')).not.toBeNull();
  });

  it('shows explicit placeholders when no recording snapshot exists', () => {
    render(makeEntry({ generation: null, audio_generated_at: null }));

    expect(metadataChip().textContent).toContain('не озвучено');
    act(() => metadataChip().click());
    expect(metadataPopover()?.textContent).toContain('—');
    act(() => metadataChip().click());
  });

  it('edits the title with Enter and shows the new value immediately', () => {
    render(makeEntry());

    act(() => buttonByLabel('Тёмная сторона инлайнинга').click());
    const input = titleInput();
    expect(input.value).toBe('Тёмная сторона инлайнинга');
    typeInto(input, '  Новое имя  ');
    keyDown(input, 'Enter');

    expect(setEntryTitle).toHaveBeenCalledWith('entry-1', 'Новое имя');
    expect(host.textContent).toContain('Новое имя');
    expect(
      host.querySelector('input[aria-label="Заголовок записи"]'),
    ).toBeNull();
  });

  it('saves the title on blur', () => {
    render(makeEntry());

    act(() => buttonByLabel('Тёмная сторона инлайнинга').click());
    const input = titleInput();
    input.focus();
    typeInto(input, 'Сохранено по blur');
    act(() => input.blur());

    expect(setEntryTitle).toHaveBeenCalledWith('entry-1', 'Сохранено по blur');
  });

  it('commits the title when focus moves to the metadata chip', () => {
    render(makeEntry());

    act(() => buttonByLabel('Тёмная сторона инлайнинга').click());
    const input = titleInput();
    typeInto(input, 'Сохранено у чипа');
    blurTo(input, metadataChip());

    expect(setEntryTitle).toHaveBeenCalledWith('entry-1', 'Сохранено у чипа');
  });

  it('cancels title editing with Escape without calling IPC', () => {
    render(makeEntry());

    act(() => buttonByLabel('Тёмная сторона инлайнинга').click());
    const input = titleInput();
    typeInto(input, 'не сохранять');
    keyDown(input, 'Escape');

    expect(setEntryTitle).not.toHaveBeenCalled();
    expect(host.textContent).toContain('Тёмная сторона инлайнинга');
  });

  it('clears the title to null and falls back to the derived title', () => {
    render(makeEntry());

    act(() => buttonByLabel('Тёмная сторона инлайнинга').click());
    const input = titleInput();
    typeInto(input, '   ');
    keyDown(input, 'Enter');

    expect(setEntryTitle).toHaveBeenCalledWith('entry-1', null);
    expect(host.textContent).toContain('Установка');
  });

  it('rolls the title back and shows a red toast when IPC fails', async () => {
    setEntryTitle.mockRejectedValueOnce(new Error('boom'));
    render(makeEntry());

    act(() => buttonByLabel('Тёмная сторона инлайнинга').click());
    const input = titleInput();
    typeInto(input, 'Откатится');
    keyDown(input, 'Enter');

    expect(host.textContent).toContain('Откатится');
    await vi.waitFor(() => {
      expect(showNotification).toHaveBeenCalledWith(
        expect.objectContaining({ color: 'red' }),
      );
    });
    expect(host.textContent).not.toContain('Откатится');
    expect(host.textContent).toContain('Тёмная сторона инлайнинга');
  });

  it('offers the empty note state and saves the note with Ctrl+Enter', () => {
    render(makeEntry({ note: null }));

    act(() => buttonByText('Добавить заметку').click());
    const textarea = noteTextarea();
    typeInto(textarea, '  новая заметка\nвторая строка  ');
    keyDown(textarea, 'Enter', { ctrlKey: true });

    expect(setEntryNote).toHaveBeenCalledWith(
      'entry-1',
      'новая заметка\nвторая строка',
    );
    expect(host.textContent).toContain('новая заметка');
  });

  it('cancels note editing with Escape without calling IPC', () => {
    render(makeEntry());

    act(() => buttonByLabel('Редактировать заметку').click());
    const textarea = noteTextarea();
    typeInto(textarea, 'не сохранять');
    keyDown(textarea, 'Escape');

    expect(setEntryNote).not.toHaveBeenCalled();
    expect(host.textContent).toContain('вернуться к бенчмаркам Wasm');
  });

  it('keeps an open note draft when the entry updates (status change)', () => {
    render(makeEntry());
    act(() => buttonByLabel('Редактировать заметку').click());
    const textarea = noteTextarea();
    typeInto(textarea, 'черновик заметки');

    render(makeEntry({ status: 'processing', note: 'вернуться к бенчмаркам Wasm' }));

    expect(noteTextarea().value).toBe('черновик заметки');
  });

  it('keeps an open title draft when the entry updates (status change)', () => {
    render(makeEntry());
    act(() => buttonByLabel('Тёмная сторона инлайнинга').click());
    const input = titleInput();
    typeInto(input, 'черновик заголовка');

    render(makeEntry({ status: 'processing' }));

    expect(titleInput().value).toBe('черновик заголовка');
  });

  it('applies an incoming note when no draft is open', () => {
    render(makeEntry());
    render(makeEntry({ note: 'заметка извне' }));

    expect(host.textContent).toContain('заметка извне');
  });

  it('expands a clamped note and collapses it again', () => {
    // jsdom has no layout: make the clamp report hidden overflow.
    Object.defineProperty(HTMLElement.prototype, 'scrollHeight', {
      configurable: true,
      get: () => 100,
    });
    Object.defineProperty(HTMLElement.prototype, 'clientHeight', {
      configurable: true,
      get: () => 20,
    });
    try {
      render(makeEntry({ note: 'первая\nвторая\nтретья\nчетвёртая' }));

      const expand = buttonByLabel('Показать полностью');
      act(() => expand.click());
      expect(buttonByLabel('Свернуть')).not.toBeNull();

      act(() => buttonByLabel('Свернуть').click());
      expect(buttonByLabel('Показать полностью')).not.toBeNull();
    } finally {
      delete (HTMLElement.prototype as { scrollHeight?: number }).scrollHeight;
      delete (HTMLElement.prototype as { clientHeight?: number }).clientHeight;
    }
  });

  it('keeps the newer title when an earlier edit settles last', async () => {
    const first = deferred();
    const second = deferred();
    setEntryTitle
      .mockImplementationOnce(() => first.promise)
      .mockImplementationOnce(() => second.promise);
    render(makeEntry());

    act(() => buttonByLabel('Тёмная сторона инлайнинга').click());
    typeInto(titleInput(), 'Первое имя');
    keyDown(titleInput(), 'Enter');

    act(() => buttonByLabel('Первое имя').click());
    typeInto(titleInput(), 'Второе имя');
    keyDown(titleInput(), 'Enter');

    expect(setEntryTitle).toHaveBeenNthCalledWith(1, 'entry-1', 'Первое имя');
    expect(setEntryTitle).toHaveBeenNthCalledWith(2, 'entry-1', 'Второе имя');

    // The newer write echoes first, then the superseded one settles last with
    // its older value: the header must keep the edit the user made last.
    await act(async () => {
      second.resolve();
      await Promise.resolve();
    });
    render(makeEntry({ title: 'Второе имя' }));

    await act(async () => {
      first.resolve();
      await Promise.resolve();
    });
    render(makeEntry({ title: 'Первое имя' }));

    expect(host.textContent).toContain('Второе имя');
    expect(host.textContent).not.toContain('Первое имя');
  });

  it('ignores a superseded title rejection after a newer edit resolved', async () => {
    const first = deferred();
    setEntryTitle
      .mockImplementationOnce(() => first.promise)
      .mockResolvedValueOnce(undefined);
    render(makeEntry());

    act(() => buttonByLabel('Тёмная сторона инлайнинга').click());
    typeInto(titleInput(), 'Первое имя');
    keyDown(titleInput(), 'Enter');

    act(() => buttonByLabel('Первое имя').click());
    typeInto(titleInput(), 'Второе имя');
    keyDown(titleInput(), 'Enter');

    await act(async () => {
      await Promise.resolve();
    });
    await act(async () => {
      first.reject(new Error('boom'));
      await Promise.resolve();
    });

    expect(host.textContent).toContain('Второе имя');
    expect(host.textContent).not.toContain('Тёмная сторона инлайнинга');
    expect(showNotification).not.toHaveBeenCalled();
  });

  it('ignores a superseded note rejection after a newer edit resolved', async () => {
    const first = deferred();
    setEntryNote
      .mockImplementationOnce(() => first.promise)
      .mockResolvedValueOnce(undefined);
    render(makeEntry());

    act(() => buttonByLabel('Редактировать заметку').click());
    typeInto(noteTextarea(), 'первая заметка');
    keyDown(noteTextarea(), 'Enter', { ctrlKey: true });

    act(() => buttonByLabel('Редактировать заметку').click());
    typeInto(noteTextarea(), 'вторая заметка');
    keyDown(noteTextarea(), 'Enter', { ctrlKey: true });

    await act(async () => {
      first.reject(new Error('boom'));
      await Promise.resolve();
    });

    expect(host.textContent).toContain('вторая заметка');
    expect(showNotification).not.toHaveBeenCalled();
  });

  it('caps title and note by code points, keeping an astral character whole', () => {
    render(makeEntry());

    act(() => buttonByLabel('Тёмная сторона инлайнинга').click());
    typeInto(titleInput(), `${'ж'.repeat(199)}😀хвост`);
    keyDown(titleInput(), 'Enter');
    const title = setEntryTitle.mock.calls[0]?.[1] as string;
    expect(title).toBe(`${'ж'.repeat(199)}😀`);
    expect(Array.from(title)).toHaveLength(200);

    act(() => buttonByLabel('Редактировать заметку').click());
    typeInto(noteTextarea(), `${'ж'.repeat(1999)}😀хвост`);
    keyDown(noteTextarea(), 'Enter', { ctrlKey: true });
    const note = setEntryNote.mock.calls[0]?.[1] as string;
    expect(note).toBe(`${'ж'.repeat(1999)}😀`);
    expect(Array.from(note)).toHaveLength(2000);
  });

  it('seeds the editor with the derived title for a legacy entry', () => {
    render(makeEntry({ title: null }));

    act(() => buttonByLabel('Установка').click());

    expect(titleInput().value).toBe('Установка');
  });

  it('stores a value equal to the derived title as null', () => {
    render(makeEntry({ title: 'Своё имя' }));

    act(() => buttonByLabel('Своё имя').click());
    typeInto(titleInput(), '  Установка  ');
    keyDown(titleInput(), 'Enter');

    expect(setEntryTitle).toHaveBeenCalledWith('entry-1', null);
    expect(host.textContent).toContain('Установка');
  });

  it('keeps the editor open while Tab moves focus inside the title row', () => {
    render(makeEntry());

    act(() => buttonByLabel('Тёмная сторона инлайнинга').click());
    const input = titleInput();
    typeInto(input, 'Новое имя');

    blurTo(input, buttonByText('Сохранить'));
    expect(titleInput()).not.toBeNull();
    expect(setEntryTitle).not.toHaveBeenCalled();

    blurTo(titleInput(), buttonByText('Отмена'));
    expect(setEntryTitle).not.toHaveBeenCalled();

    act(() => buttonByText('Сохранить').click());
    expect(setEntryTitle).toHaveBeenCalledWith('entry-1', 'Новое имя');
  });

  it('returns focus to the title button after Enter and to the note pencil after Escape', () => {
    render(makeEntry());

    act(() => buttonByLabel('Тёмная сторона инлайнинга').click());
    const input = titleInput();
    input.focus();
    typeInto(input, 'Новое имя');
    keyDown(input, 'Enter');
    expect(document.activeElement).toBe(buttonByLabel('Новое имя'));

    act(() => buttonByLabel('Редактировать заметку').click());
    const textarea = noteTextarea();
    textarea.focus();
    keyDown(textarea, 'Escape');
    expect(document.activeElement).toBe(buttonByLabel('Редактировать заметку'));
  });

  it('does not commit a plain Enter in the note', () => {
    render(makeEntry());

    act(() => buttonByLabel('Редактировать заметку').click());
    typeInto(noteTextarea(), 'строка');
    keyDown(noteTextarea(), 'Enter');

    expect(setEntryNote).not.toHaveBeenCalled();
    expect(noteTextarea()).not.toBeNull();
  });

  it('saves the note on blur', () => {
    render(makeEntry({ note: null }));

    act(() => buttonByText('Добавить заметку').click());
    typeInto(noteTextarea(), '  заметка  ');
    act(() => noteTextarea().blur());

    expect(setEntryNote).toHaveBeenCalledWith('entry-1', 'заметка');
  });

  it('clears a blank note to null on blur', () => {
    render(makeEntry());

    act(() => buttonByLabel('Редактировать заметку').click());
    typeInto(noteTextarea(), '   ');
    act(() => noteTextarea().blur());

    expect(setEntryNote).toHaveBeenCalledWith('entry-1', null);
  });

  it('rolls the note back and shows a red toast when IPC fails', async () => {
    setEntryNote.mockRejectedValueOnce(new Error('boom'));
    render(makeEntry());

    act(() => buttonByLabel('Редактировать заметку').click());
    typeInto(noteTextarea(), 'Откатится');
    keyDown(noteTextarea(), 'Enter', { ctrlKey: true });

    expect(host.textContent).toContain('Откатится');
    await vi.waitFor(() => {
      expect(showNotification).toHaveBeenCalledWith(
        expect.objectContaining({ color: 'red' }),
      );
    });
    expect(host.textContent).not.toContain('Откатится');
    expect(host.textContent).toContain('вернуться к бенчмаркам Wasm');
  });

  it('commits an open note draft when the entry changes', () => {
    render(makeEntry());
    act(() => buttonByLabel('Редактировать заметку').click());
    typeInto(noteTextarea(), 'черновик A');

    render(
      makeEntry({
        id: 'entry-2',
        title: 'Другая запись',
        note: null,
        original_text: 'Текст второй записи',
      }),
    );

    expect(setEntryNote).toHaveBeenCalledWith('entry-1', 'черновик A');
    expect(setEntryTitle).not.toHaveBeenCalled();
    expect(
      host.querySelector('textarea[aria-label="Заметка к записи"]'),
    ).toBeNull();
    expect(host.textContent).toContain('Другая запись');
  });
});
