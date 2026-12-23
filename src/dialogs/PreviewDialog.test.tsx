// @vitest-environment jsdom
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { MantineProvider } from '@mantine/core';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../lib/tauri', () => ({
  commands: {
    previewNormalize: vi.fn(),
    savePreviewSource: vi.fn(),
  },
}));

vi.mock('@tauri-apps/plugin-opener', () => ({
  openUrl: vi.fn(),
  revealItemInDir: vi.fn(),
}));

vi.mock('@tauri-apps/plugin-clipboard-manager', () => ({
  writeText: vi.fn(),
}));

vi.mock('@mantine/notifications', () => ({
  notifications: { show: vi.fn(), hide: vi.fn() },
}));

import { PreviewDialog } from './PreviewDialog';
import type { UnreadableCharacter } from '../lib/tauri';
import { commands } from '../lib/tauri';
import { openUrl, revealItemInDir } from '@tauri-apps/plugin-opener';
import { notifications } from '@mantine/notifications';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { useLocaleStore } from '../stores/locale';

const previewNormalize = vi.mocked(commands.previewNormalize);
const openUrlMock = vi.mocked(openUrl);
const showMock = vi.mocked(notifications.show);
const hideMock = vi.mocked(notifications.hide);
const revealItemInDirMock = vi.mocked(revealItemInDir);
const savePreviewSourceMock = vi.mocked(commands.savePreviewSource);
const writeTextMock = vi.mocked(writeText);

const TEXT = 'Вызови getUserData() через API';
/** A source whose encoded issue URL cannot fit GitHub's request line. */
const LONG_TEXT = 'я'.repeat(1000);
/** File-wide polling budget for the edit debounce. The preview request is
 *  debounced by real window.setTimeout — fake timers don't reach it in
 *  jsdom, so the suite polls with waitFor (repo test convention) and waits
 *  out the debounce. */
const DEBOUNCE_WAIT = { timeout: 3000, interval: 50 };

interface HarnessProps {
  onSynthesize?: () => void;
  onCancel?: () => void;
}

function Harness({ onSynthesize = vi.fn(), onCancel = vi.fn() }: HarnessProps) {
  return (
    <MantineProvider>
      <PreviewDialog
        text={TEXT}
        opened
        onSynthesize={onSynthesize}
        onCancel={onCancel}
      />
    </MantineProvider>
  );
}

describe('PreviewDialog normalization explainer', () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    previewNormalize.mockReset().mockResolvedValue({ normalized: 'нормализованный текст', unreadable: null });
    openUrlMock.mockReset().mockResolvedValue(undefined);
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

  function render() {
    act(() => {
      root.render(<Harness />);
    });
  }

  function helpButton(): HTMLButtonElement | null {
    const el = document.body.querySelector(
      'button[aria-label="Что такое нормализация"]',
    );
    return el instanceof HTMLButtonElement ? el : null;
  }
  /** The preview request is debounced by 1 s of real window.setTimeout —
   *  fake timers don't reach it in jsdom, so the suite polls with waitFor. */
  const DEBOUNCE_WAIT = { timeout: 3000, interval: 50 };


  it('shows the explainer line on open', () => {
    render();
    expect(document.body.textContent).toContain(
      'Нормализация готовит технический текст к озвучке',
    );
  });

  it('help control toggles the details popover and opens the README link', () => {
    render();
    expect(document.body.textContent).not.toContain('Переписывается всё');

    const button = helpButton();
    expect(button, 'help button with aria-label rendered').toBeTruthy();
    act(() => {
      button!.click();
    });
    expect(document.body.textContent).toContain('Переписывается всё');

    const link = Array.from(document.body.querySelectorAll('a')).find((a) =>
      a.textContent?.includes('Подробнее'),
    );
    expect(link, 'README link rendered').toBeTruthy();
    act(() => {
      link!.click();
    });
    expect(openUrlMock).toHaveBeenCalledWith(
      'https://github.com/xilec/RuVox#нормализация',
    );
    expect(showMock).not.toHaveBeenCalled();
  });

  it('README link follows the active UI language', () => {
    useLocaleStore.setState({ locale: 'en' });
    render();
    const button = document.body.querySelector(
      'button[aria-label="About normalization"]',
    );
    expect(button, 'help button with localized aria-label').toBeTruthy();
    act(() => {
      (button as HTMLButtonElement).click();
    });
    const link = Array.from(document.body.querySelectorAll('a')).find((a) =>
      a.textContent?.includes('README'),
    );
    expect(link, 'README link rendered').toBeTruthy();
    act(() => {
      link!.click();
    });
    expect(openUrlMock).toHaveBeenCalledWith(
      'https://github.com/xilec/RuVox#normalization',
    );
  });

  it('a failed README open surfaces a red error notification', async () => {
    openUrlMock.mockRejectedValueOnce(new Error('boom'));
    render();
    const button = helpButton();
    expect(button).toBeTruthy();
    act(() => {
      button!.click();
    });
    const link = Array.from(document.body.querySelectorAll('a')).find((a) =>
      a.textContent?.includes('Подробнее'),
    );
    expect(link, 'README link rendered').toBeTruthy();
    await act(async () => {
      link!.click();
      await Promise.resolve();
    });
    expect(showMock).toHaveBeenCalledWith(
      expect.objectContaining({ color: 'red', title: 'Ошибка', message: 'boom' }),
    );
  });

  it('first ESC closes the help popover, second ESC cancels the dialog', () => {
    const onCancel = vi.fn();
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog text={TEXT} opened onSynthesize={vi.fn()} onCancel={onCancel} />
        </MantineProvider>,
      );
    });
    const button = helpButton();
    expect(button).toBeTruthy();
    act(() => {
      button!.click();
    });
    expect(document.body.textContent).toContain('Переписывается всё');
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    });
    expect(onCancel).not.toHaveBeenCalled();
    expect(document.body.textContent).not.toContain('Переписывается всё');
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    });
    expect(onCancel).toHaveBeenCalledTimes(1);
  });
  it('focuses the confirm button on open so Enter confirms synthesis', async () => {
    const onSynthesize = vi.fn();
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={TEXT}
            opened
            onSynthesize={onSynthesize}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
    // Wait out the 1 s debounce: while normalization is in flight the confirm
    // button is disabled and Enter must not fire.
    await vi.waitFor(
      () => expect(previewNormalize).toHaveBeenCalledTimes(1),
      DEBOUNCE_WAIT,
    );

    // The dialog moved focus to «Синтезировать» on open (the focus effect runs
    // on a 0 ms timer after mount).
    await vi.waitFor(() => {
      const confirm = Array.from(document.body.querySelectorAll('button')).find(
        (b) => b.textContent === 'Синтезировать',
      );
      expect(document.activeElement, 'confirm button focused').toBe(confirm);
    });
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    });
    expect(onSynthesize).toHaveBeenCalledTimes(1);
    expect(onSynthesize).toHaveBeenCalledWith(TEXT, false, true, 'plain');
  });
  it('ESC does nothing while suppressed and works again once unsuppressed', () => {
    const onCancel = vi.fn();
    const renderDialog = (suppressed: boolean) =>
      act(() => {
        root.render(
          <MantineProvider>
            <PreviewDialog
              text={TEXT}
              opened
              suppressed={suppressed}
              onSynthesize={vi.fn()}
              onCancel={onCancel}
            />
          </MantineProvider>,
        );
      });

    // Suppression arrives after the dialog is already listening (dictionary
    // modal opened over the preview): the stale listener must be detached.
    renderDialog(false);
    renderDialog(true);
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    });
    expect(onCancel).not.toHaveBeenCalled();

    renderDialog(false);
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    });
    expect(onCancel).toHaveBeenCalledTimes(1);
  });


  it('Enter while normalization is loading does not confirm', () => {
    const onSynthesize = vi.fn();
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={TEXT}
            opened
            onSynthesize={onSynthesize}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
    // Immediately after render the debounced request is still in flight.
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    });
    expect(onSynthesize).not.toHaveBeenCalled();
  });

  it('Enter from a focused textarea does not confirm', async () => {
    const onSynthesize = vi.fn();
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={TEXT}
            opened
            onSynthesize={onSynthesize}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
    await vi.waitFor(
      () => expect(previewNormalize).toHaveBeenCalledTimes(1),
      DEBOUNCE_WAIT,
    );
    // Enter edit mode and focus the textarea: Enter belongs to it.
    const edit = Array.from(document.body.querySelectorAll('button')).find(
      (b) => b.textContent === 'Редактировать',
    );
    expect(edit, 'edit button rendered').toBeTruthy();
    act(() => {
      edit!.click();
    });
    const textarea = document.body.querySelector('textarea');
    expect(textarea, 'edit textarea rendered').toBeTruthy();
    act(() => {
      textarea!.focus();
      textarea!.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    });
    expect(onSynthesize).not.toHaveBeenCalled();
  });

  it('a later normalization settle does not steal focus from the edit textarea', async () => {
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={TEXT}
            opened
            onSynthesize={vi.fn()}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
    await vi.waitFor(
      () => expect(previewNormalize).toHaveBeenCalledTimes(1),
      DEBOUNCE_WAIT,
    );
    // Enter edit mode and focus the textarea.
    const edit = Array.from(document.body.querySelectorAll('button')).find(
      (b) => b.textContent === 'Редактировать',
    );
    act(() => {
      edit!.click();
    });
    const textarea = document.body.querySelector('textarea');
    act(() => {
      textarea!.focus();
    });
    // Type: the debounce re-normalizes; when it settles the focus claim must
    // not move focus away from the textarea (the user is mid-edit).
    act(() => {
      const setter = Object.getOwnPropertyDescriptor(
        window.HTMLTextAreaElement.prototype,
        'value',
      )?.set;
      setter?.call(textarea, TEXT + ' x');
      textarea!.dispatchEvent(new Event('input', { bubbles: true }));
    });
    await vi.waitFor(
      () => expect(previewNormalize).toHaveBeenCalledTimes(2),
      DEBOUNCE_WAIT,
    );
    // Give the focus claim effect a chance to run, then assert focus stayed.
    await new Promise((r) => setTimeout(r, 50));
    expect(document.activeElement).toBe(textarea);
  });

  it('a focused source-format Select keeps its native Enter', async () => {
    const onSynthesize = vi.fn();
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={TEXT}
            opened
            onSynthesize={onSynthesize}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
    await vi.waitFor(
      () => expect(previewNormalize).toHaveBeenCalledTimes(1),
      DEBOUNCE_WAIT,
    );
    // The Select lives in the footer but is not a footer *control*: Enter on it
    // must not be intercepted into a click (which would synthesize or toggle).
    const select = document.body.querySelector<HTMLInputElement>(
      'input[aria-label="Формат источника"]',
    );
    expect(select, 'format select rendered').toBeTruthy();
    act(() => {
      select!.focus();
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    });
    expect(onSynthesize).not.toHaveBeenCalled();
  });

  it('Enter does not confirm while the help popover is open', async () => {
    const onSynthesize = vi.fn();
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={TEXT}
            opened
            onSynthesize={onSynthesize}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
    await vi.waitFor(
      () => expect(previewNormalize).toHaveBeenCalledTimes(1),
      DEBOUNCE_WAIT,
    );
    const button = helpButton();
    expect(button).toBeTruthy();
    act(() => {
      button!.click();
    });
    expect(document.body.textContent).toContain('Переписывается всё');
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    });
    expect(onSynthesize).not.toHaveBeenCalled();
  });

  it('ArrowLeft/Right walk the footer action buttons from the focused one', async () => {
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={TEXT}
            opened
            onSynthesize={vi.fn()}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
    await vi.waitFor(
      () => expect(previewNormalize).toHaveBeenCalledTimes(1),
      DEBOUNCE_WAIT,
    );
    // Focus starts on «Синтезировать» (the last footer action button).
    await vi.waitFor(() => {
      const confirm = Array.from(document.body.querySelectorAll('button')).find(
        (b) => b.textContent === 'Синтезировать',
      );
      expect(document.activeElement).toBe(confirm);
    });

    // ArrowLeft moves to «Редактировать» (the button to its left).
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft' }));
    });
    const edit = Array.from(document.body.querySelectorAll('button')).find(
      (b) => b.textContent === 'Редактировать',
    );
    expect(document.activeElement).toBe(edit);

    // ArrowRight goes back to «Синтезировать».
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight' }));
    });
    const confirm = Array.from(document.body.querySelectorAll('button')).find(
      (b) => b.textContent === 'Синтезировать',
    );
    expect(document.activeElement).toBe(confirm);
  });
  it('ArrowLeft/Right also walk the checkboxes and the switch', async () => {
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={TEXT}
            opened
            onSynthesize={vi.fn()}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
    await vi.waitFor(
      () => expect(previewNormalize).toHaveBeenCalledTimes(1),
      DEBOUNCE_WAIT,
    );
    const confirmBtn = Array.from(
      document.body.querySelectorAll('button'),
    ).find((b) => b.textContent === 'Синтезировать');
    await vi.waitFor(() => {
      expect(document.activeElement).toBe(confirmBtn);
    });

    // The walk covers every footer control, not just buttons.
    const footerControls = Array.from(
      document.body.querySelectorAll<HTMLElement>(
        '[data-preview-footer] button, [data-preview-footer] input[type="checkbox"], [data-preview-footer] [role="switch"]',
      ),
    ).filter((el) => !el.hasAttribute('disabled'));
    expect(footerControls.length).toBeGreaterThan(3);

    // From «Синтезировать» (last) walk left to the end of the chain.
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft' }));
    });
    expect(document.activeElement).not.toBe(confirmBtn);
    let guard = 0;
    while (document.activeElement !== footerControls[0] && guard < 20) {
      act(() => {
        window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft' }));
      });
      guard += 1;
    }
    expect(document.activeElement).toBe(footerControls[0]);

    // And back to «Синтезировать» with ArrowRight.
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight' }));
    });
    guard = 0;
    while (document.activeElement !== confirmBtn && guard < 20) {
      act(() => {
        window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight' }));
      });
      guard += 1;
    }
    expect(document.activeElement).toBe(confirmBtn);
  });

  it('Enter on a focused checkbox toggles it instead of confirming', async () => {
    const onSynthesize = vi.fn();
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={TEXT}
            opened
            onSynthesize={onSynthesize}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
    await vi.waitFor(
      () => expect(previewNormalize).toHaveBeenCalledTimes(1),
      DEBOUNCE_WAIT,
    );
    // Focus the «Синхронный скроллинг» checkbox (it carries the attribute).
    const syncCheckbox = document.body.querySelector(
      '[data-preview-footer] input[type="checkbox"]',
    ) as HTMLInputElement;
    expect(syncCheckbox, 'footer checkbox rendered').toBeTruthy();
    act(() => {
      syncCheckbox.focus();
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    });
    expect(syncCheckbox.checked).toBe(true);
    expect(onSynthesize).not.toHaveBeenCalled();
  });

  it('Space on a focused switch toggles it instead of confirming', async () => {
    const onSynthesize = vi.fn();
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={TEXT}
            opened
            onSynthesize={onSynthesize}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
    await vi.waitFor(
      () => expect(previewNormalize).toHaveBeenCalledTimes(1),
      DEBOUNCE_WAIT,
    );
    const readNow = document.body.querySelector(
      '[data-preview-footer] [role="switch"]',
    ) as HTMLInputElement;
    expect(readNow, 'Read Now switch rendered').toBeTruthy();
    expect(readNow.checked).toBe(true);
    act(() => {
      readNow.focus();
      window.dispatchEvent(new KeyboardEvent('keydown', { key: ' ' }));
    });
    expect(readNow.checked).toBe(false);
    expect(onSynthesize).not.toHaveBeenCalled();
  });

  it('Enter on a focused non-primary button activates that button', async () => {
    const onSynthesize = vi.fn();
    const onCancel = vi.fn();
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={TEXT}
            opened
            onSynthesize={onSynthesize}
            onCancel={onCancel}
          />
        </MantineProvider>,
      );
    });
    await vi.waitFor(
      () => expect(previewNormalize).toHaveBeenCalledTimes(1),
      DEBOUNCE_WAIT,
    );
    // Focus «Отмена» and press Enter: it must cancel, not synthesize.
    const cancel = Array.from(document.body.querySelectorAll('button')).find(
      (b) => b.textContent === 'Отмена',
    ) as HTMLButtonElement;
    expect(cancel, 'cancel button rendered').toBeTruthy();
    act(() => {
      cancel.focus();
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    });
    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(onSynthesize).not.toHaveBeenCalled();
  });


  it('ArrowLeft does nothing when focus is outside the footer actions', async () => {
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={TEXT}
            opened
            onSynthesize={vi.fn()}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
    await vi.waitFor(
      () => expect(previewNormalize).toHaveBeenCalledTimes(1),
      DEBOUNCE_WAIT,
    );
    // Blur the confirm button (focus leaves the footer): arrows stay inert.
    act(() => {
      (document.activeElement as HTMLElement | null)?.blur();
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft' }));
    });
    expect(document.activeElement).toBe(document.body);
  });
});

describe('PreviewDialog initial preview latency', () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    previewNormalize
      .mockReset()
      .mockResolvedValue({ normalized: 'нормализованный текст', unreadable: null });
    useLocaleStore.setState({ locale: 'ru' });
    host = document.createElement('div');
    document.body.appendChild(host);
    root = createRoot(host);
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
  });

  function renderPreview(opened: boolean, text: string = TEXT) {
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={text}
            opened={opened}
            onSynthesize={vi.fn()}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
  }

  it('fires the first normalization request immediately on open', () => {
    renderPreview(true);
    // The mount effect issues the request synchronously, without waiting out
    // DEBOUNCE_MS — the whole point of the initial-preview-latency fix.
    expect(previewNormalize).toHaveBeenCalledTimes(1);
  });

  it('re-fires immediately on a fresh open of the same instance', () => {
    renderPreview(true);
    expect(previewNormalize).toHaveBeenCalledTimes(1);

    // Closing and reopening resets the per-open flag, so the next preview
    // request again skips the debounce.
    renderPreview(false);
    renderPreview(true);
    expect(previewNormalize).toHaveBeenCalledTimes(2);
  });

  it('re-fires immediately on a fresh open carrying different text', () => {
    renderPreview(true);
    expect(previewNormalize).toHaveBeenCalledTimes(1);

    // The reported bug: closing, copying a NEW text to the clipboard and
    // reopening must still normalize immediately. An effect-based reset of
    // the per-open flag ran after the normalization effect of the same
    // commit, so the fresh open waited out the debounce and normalized the
    // previous text.
    renderPreview(false);
    renderPreview(true, 'Совсем другой текст из буфера');
    expect(previewNormalize).toHaveBeenCalledTimes(2);
    expect(previewNormalize).toHaveBeenLastCalledWith('Совсем другой текст из буфера');
  });

  it('settles the loading state after a re-open with different text', async () => {
    renderPreview(true);
    renderPreview(false);
    renderPreview(true, 'Другой текст из буфера');
    expect(previewNormalize).toHaveBeenCalledTimes(2);

    // The open effect mirrors `text` into `editedText` one commit later, which
    // re-enters the normalization effect. The dedup guard skips that repeat,
    // so it must not leave `loading` on — the pane would spin forever.
    await vi.waitFor(
      () => {
        const loader = document.body.querySelector('[role="progressbar"], .mantine-Loader-root');
        expect(loader, 'no loader left spinning').toBeNull();
      },
      DEBOUNCE_WAIT,
    );
    expect(document.body.textContent).toContain('Другой текст из буфера');
  });

  it('keeps the debounce for edits after the initial request', async () => {
    renderPreview(true);
    expect(previewNormalize).toHaveBeenCalledTimes(1);

    // Switch to edit mode and change the text under consideration.
    act(() => {
      const edit = Array.from(document.body.querySelectorAll('button')).find(
        (b) => b.textContent === 'Редактировать',
      );
      expect(edit, 'edit button rendered').toBeTruthy();
      (edit as HTMLButtonElement).click();
    });
    const textarea = document.body.querySelector('textarea');
    expect(textarea, 'preview textarea rendered').toBeTruthy();
    const setter = Object.getOwnPropertyDescriptor(
      HTMLTextAreaElement.prototype,
      'value',
    )!.set!;
    act(() => {
      setter.call(textarea, 'Изменил текст после открытия');
      textarea!.dispatchEvent(new Event('input', { bubbles: true }));
    });

    // The debounce is still pending, so no second request has been issued.
    expect(previewNormalize).toHaveBeenCalledTimes(1);

    // Once the debounce elapses, the edit re-normalizes.
    await vi.waitFor(
      () => {
        expect(previewNormalize).toHaveBeenCalledTimes(2);
        expect(previewNormalize).toHaveBeenLastCalledWith(
          'Изменил текст после открытия',
        );
      },
      DEBOUNCE_WAIT,
    );
  });
});

describe('PreviewDialog regeneration mode', () => {
  const MARKUP = '<p>Первый</p><p>Второй</p>';
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    previewNormalize.mockReset().mockResolvedValue({ normalized: 'нормализованный текст', unreadable: null });
    openUrlMock.mockReset().mockResolvedValue(undefined);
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

  interface RegenOptions {
    text?: string;
    onSynthesize?: (finalText: string, skip: boolean, play: boolean, format: string) => void;
    onCancel?: () => void;
  }

  function renderRegen({
    text = TEXT,
    onSynthesize = vi.fn(),
    onCancel = vi.fn(),
  }: RegenOptions = {}) {
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={text}
            opened
            mode="regenerate"
            onSynthesize={onSynthesize}
            onCancel={onCancel}
          />
        </MantineProvider>,
      );
    });
    return { onSynthesize, onCancel };
  }

  function confirmButton(): HTMLButtonElement {
    const el = Array.from(document.body.querySelectorAll('button')).find(
      (b) => b.textContent === 'Перегенерировать',
    );
    expect(el, 'confirm button labeled «Перегенерировать»').toBeTruthy();
    return el!;
  }

  /** The preview request is debounced by a real window.setTimeout —
   *  fake timers don't reach it in jsdom, so the suite polls with waitFor
   *  (repo test convention) and waits out the debounce. */
  const DEBOUNCE_WAIT = { timeout: 3000, interval: 50 };

  it('hides edit, the format selector, and the opt-out; keeps the shared controls', () => {
    renderRegen();

    expect(document.body.textContent).not.toContain('Редактировать');
    expect(document.body.textContent).not.toContain('Больше не показывать этот диалог');
    expect(document.body.textContent).not.toContain('Синтезировать');
    expect(
      document.body.querySelector('input[aria-label="Формат источника"]'),
    ).toBeNull();
    expect(document.body.textContent).toContain('Читать сейчас');
    expect(document.body.textContent).toContain('Синхронный скроллинг');
    expect(confirmButton()).toBeTruthy();
  });

  it('normalizes the stored text as-is, without re-extracting markup', async () => {
    renderRegen({ text: MARKUP });

    await vi.waitFor(
      () => expect(previewNormalize).toHaveBeenCalledTimes(1),
      DEBOUNCE_WAIT,
    );
    // In the Add flow this markup would be detected as html and extracted
    // before the preview; regeneration must preview the raw stored text.
    expect(previewNormalize).toHaveBeenCalledWith(MARKUP);
  });

  it('confirming sends the unchanged text with the Read Now switch state', async () => {
    const onSynthesize = vi.fn();
    renderRegen({ onSynthesize });

    // The confirm button is disabled while the debounced normalization is
    // in flight; wait it out, then flip «Read Now» off (it defaults to ON).
    await vi.waitFor(
      () => expect(confirmButton().disabled).toBe(false),
      DEBOUNCE_WAIT,
    );
    const readNow = document.body.querySelector('input[role="switch"]');
    expect(readNow, 'Read Now switch rendered').toBeTruthy();
    act(() => {
      (readNow as HTMLInputElement).click();
    });

    act(() => {
      confirmButton().click();
    });
    expect(onSynthesize).toHaveBeenCalledTimes(1);
    expect(onSynthesize).toHaveBeenCalledWith(TEXT, false, false, 'plain');
  });

  it('ESC cancels without confirming', () => {
    const onSynthesize = vi.fn();
    const onCancel = vi.fn();
    renderRegen({ onSynthesize, onCancel });

    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    });
    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(onSynthesize).not.toHaveBeenCalled();
  });

  it('Enter confirms regeneration like the confirm button', async () => {
    const onSynthesize = vi.fn();
    renderRegen({ onSynthesize });

    // Wait out the debounce: while normalization is in flight the confirm is
    // disabled and Enter must not fire.
    await vi.waitFor(
      () => expect(confirmButton().disabled).toBe(false),
      DEBOUNCE_WAIT,
    );
    act(() => {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter' }));
    });
    expect(onSynthesize).toHaveBeenCalledTimes(1);
    expect(onSynthesize).toHaveBeenCalledWith(TEXT, false, true, 'plain');
  });

  it('keeps the confirm enabled when the stored text has an unreadable character', async () => {
    // The entry text cannot be edited here: blocking the only action would
    // make the entry unregenerable (preview-dialog spec, "Unreadable
    // character").
    previewNormalize.mockResolvedValue({
      normalized: 'фит квалити',
      unreadable: {
        character: '|',
        codepoint: 124,
        char_index: 12,
        source_line: 3,
        source_column: 5,
        source_snippet: 'фит|квалити',
        engine: 'teratts',
      },
    });
    renderRegen();

    await vi.waitFor(() => {
      expect(
        document.body.querySelector('[data-testid="preview-unreadable"]'),
      ).toBeTruthy();
    }, DEBOUNCE_WAIT);
    expect(confirmButton().disabled).toBe(false);
    // Nothing is blocked here, so the button is not described by the card.
    expect(confirmButton().getAttribute('aria-describedby')).toBeNull();
  });
});

const UNREADABLE: UnreadableCharacter = {
  character: '|',
  codepoint: 124,
  char_index: 12,
  source_line: 3,
  source_column: 5,
  source_snippet: 'фит|квалити',
  engine: 'teratts',
};

describe('PreviewDialog unreadable character', () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    previewNormalize
      .mockReset()
      .mockResolvedValue({ normalized: 'фит квалити', unreadable: UNREADABLE });
    savePreviewSourceMock
      .mockReset()
      .mockResolvedValue('/tmp/bug-reports/2026-12-11T16-00-00.txt');
    writeTextMock.mockReset().mockResolvedValue(undefined);
    openUrlMock.mockReset().mockResolvedValue(undefined);
    showMock.mockReset();
    hideMock.mockReset();
    revealItemInDirMock.mockReset().mockResolvedValue(undefined);
    useLocaleStore.setState({ locale: 'ru' });
    host = document.createElement('div');
    document.body.appendChild(host);
    root = createRoot(host);
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
  });

  const DEBOUNCE_WAIT = { timeout: 3000, interval: 50 };
  function screenCard(): Element | null {
    return document.body.querySelector('[data-testid="preview-unreadable"]');
  }

  async function renderDialog(text: string = TEXT) {
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={text}
            opened
            onSynthesize={vi.fn()}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
    // Same debounce convention as the regeneration block: poll instead of
    // sleeping a fixed duration, so changing DEBOUNCE_MS cannot silently make
    // these tests assert on a not-yet-resolved state.
    await vi.waitFor(() => {
      expect(screenCard()).toBeTruthy();
    }, DEBOUNCE_WAIT);
  }

  function card(): HTMLElement {
    const el = document.body.querySelector('[data-testid="preview-unreadable"]');
    expect(el, 'unreadable card rendered').toBeTruthy();
    return el as HTMLElement;
  }

  function confirmButton(): HTMLButtonElement {
    const el = Array.from(document.body.querySelectorAll('button')).find(
      (b) => b.textContent === 'Синтезировать',
    );
    expect(el, 'confirm button rendered').toBeTruthy();
    return el as HTMLButtonElement;
  }

  function buttonWithText(label: string): HTMLButtonElement {
    const el = Array.from(document.body.querySelectorAll('button')).find(
      (b) => b.textContent === label,
    );
    expect(el, `button «${label}» rendered`).toBeTruthy();
    return el as HTMLButtonElement;
  }

  it('shows the card instead of the text and disables synthesis', async () => {
    await renderDialog();
    card();
    expect(document.body.textContent).toContain('Символ вне алфавита движка');
    expect(document.body.textContent).toContain('U+007C');
    expect(document.body.textContent).toContain('Строка 3, колонка 5');
    expect(document.body.textContent).toContain('фит|квалити');
    expect(document.body.textContent).not.toContain('фит квалити');
    expect(confirmButton().disabled).toBe(true);
  });

  it('falls focus back to «Редактировать» while synthesis is blocked', async () => {
    await renderDialog();
    card();
    // The confirm button is disabled by the unreadable card, so focus cannot
    // land on it: the dialog claims «Редактировать» instead, so the user can
    // fix the text with the keyboard.
    await vi.waitFor(() => {
      const edit = Array.from(document.body.querySelectorAll('button')).find(
        (b) => b.textContent === 'Редактировать',
      );
      expect(document.activeElement, 'edit button focused').toBe(edit);
      expect(confirmButton().disabled).toBe(true);
    });
  });

  it('copies the bug prompt after dumping the source', async () => {
    await renderDialog();
    const item = buttonWithText('Скопировать промпт ошибки');

    await act(async () => {
      item.click();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(savePreviewSourceMock).toHaveBeenCalledTimes(1);
    expect(writeTextMock).toHaveBeenCalledTimes(1);
    const prompt = String(writeTextMock.mock.calls[0][0]);
    expect(prompt).toContain('U+007C');
    expect(prompt).toContain('/tmp/bug-reports/2026-12-11T16-00-00.txt');
    expect(showMock).toHaveBeenCalled();
  });

  it('inlines a short source into the prefilled issue form', async () => {
    await renderDialog();
    const item = buttonWithText('Сообщить об ошибке');

    await act(async () => {
      item.click();
      await Promise.resolve();
    });

    expect(openUrlMock).toHaveBeenCalledTimes(1);
    const url = String(openUrlMock.mock.calls[0][0]);
    expect(url.startsWith('https://github.com/xilec/RuVox/issues/new?title=')).toBe(true);
    const body = new URL(url).searchParams.get('body') ?? '';
    expect(body).toContain(TEXT);
    // The form already carries the source, so no report file is written.
    expect(savePreviewSourceMock).not.toHaveBeenCalled();
    expect(showMock).not.toHaveBeenCalled();
  });

  it('saves a long source, names it in the form and offers the reveal action', async () => {
    const sourcePath = '/tmp/bug-reports/2026-12-11T16-00-00.txt';
    await renderDialog(LONG_TEXT);
    const item = buttonWithText('Сообщить об ошибке');

    await act(async () => {
      item.click();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(savePreviewSourceMock).toHaveBeenCalledTimes(1);
    expect(openUrlMock).toHaveBeenCalledTimes(1);
    const url = String(openUrlMock.mock.calls[0][0]);
    const body = new URL(url).searchParams.get('body') ?? '';
    expect(body).toContain(sourcePath);
    expect(body).toContain('attach that file');
    expect(body).not.toContain('attached to this issue');

    const shown = showMock.mock.calls[0][0] as {
      id: string;
      autoClose: boolean;
      message: ReactElement;
    };
    expect(shown.autoClose).toBe(false);

    // The notification carries the path and the button that reveals the file.
    const hintHost = document.createElement('div');
    document.body.appendChild(hintHost);
    const hintRoot = createRoot(hintHost);
    act(() => {
      hintRoot.render(<MantineProvider>{shown.message}</MantineProvider>);
    });
    const reveal = Array.from(hintHost.querySelectorAll('button')).find(
      (b) => b.textContent === 'Показать файл',
    );
    expect(reveal, 'reveal button rendered').toBeTruthy();
    act(() => {
      reveal!.click();
    });
    await vi.waitFor(() => {
      expect(revealItemInDirMock).toHaveBeenCalledWith(sourcePath);
      expect(hideMock).toHaveBeenCalledWith(shown.id);
    });
    act(() => hintRoot.unmount());
    hintHost.remove();
  });

  it('falls back to the saved file when the inline form does not open', async () => {
    openUrlMock.mockRejectedValueOnce(new Error('no browser'));
    await renderDialog();

    await act(async () => {
      buttonWithText('Сообщить об ошибке').click();
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(savePreviewSourceMock).toHaveBeenCalledTimes(1);
    expect(openUrlMock).toHaveBeenCalledTimes(2);
    const first = new URL(String(openUrlMock.mock.calls[0][0]));
    expect(first.searchParams.get('body')).toContain(TEXT);
    const second = new URL(String(openUrlMock.mock.calls[1][0]));
    expect(second.searchParams.get('body')).toContain(
      '/tmp/bug-reports/2026-12-11T16-00-00.txt',
    );
    // The failed inline open is recovered from, so nothing is reported as an
    // error and the attach hint is the only notification.
    expect(showMock).toHaveBeenCalledTimes(1);
    const hint = showMock.mock.calls[0][0] as { autoClose: boolean };
    expect(hint.autoClose).toBe(false);
  });

  it('keeps the saved path on screen when the form does not open', async () => {
    await renderDialog(LONG_TEXT);
    openUrlMock.mockRejectedValue(new Error('no browser'));

    await act(async () => {
      buttonWithText('Сообщить об ошибке').click();
      await Promise.resolve();
      await Promise.resolve();
    });

    // The hint is shown before the open, so the path survives the failure and
    // the opener error is reported on top of it.
    expect(showMock).toHaveBeenCalledTimes(2);
    const hint = showMock.mock.calls[0][0] as { autoClose: boolean };
    expect(hint.autoClose).toBe(false);
    const failure = showMock.mock.calls[1][0] as { color: string };
    expect(failure.color).toBe('red');
  });

  it('reports a failed dump instead of opening a form without the source', async () => {
    await renderDialog(LONG_TEXT);
    savePreviewSourceMock.mockRejectedValueOnce({
      code: 'report.save_failed',
      params: ['disk is full'],
    });

    await act(async () => {
      buttonWithText('Сообщить об ошибке').click();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(openUrlMock).not.toHaveBeenCalled();
    const shown = showMock.mock.calls[0][0] as { message: string };
    expect(shown.message).toContain('disk is full');
  });
  it('reports a failed dump instead of claiming the prompt was copied', async () => {
    await renderDialog();
    savePreviewSourceMock.mockRejectedValueOnce({
      code: 'report.save_failed',
      params: ['disk is full'],
    });

    await act(async () => {
      buttonWithText('Скопировать промпт ошибки').click();
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(writeTextMock).not.toHaveBeenCalled();
    const shown = showMock.mock.calls[0][0] as { message: string };
    expect(shown.message).toContain('disk is full');
  });

  it('keeps the saved path when only the clipboard fails', async () => {
    await renderDialog();
    writeTextMock.mockRejectedValueOnce(new Error('clipboard is locked'));

    await act(async () => {
      buttonWithText('Скопировать промпт ошибки').click();
      await Promise.resolve();
      await Promise.resolve();
    });

    const shown = showMock.mock.calls[0][0] as { message: string };
    expect(shown.message).toContain('/tmp/bug-reports/2026-12-11T16-00-00.txt');
    expect(shown.message).toContain('clipboard is locked');
  });

  it('clears the card when a later probe finds the text readable', async () => {
    await renderDialog();
    previewNormalize.mockResolvedValue({
      normalized: 'фит квалити',
      unreadable: null,
    });

    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={TEXT}
            opened
            engine="teratts"
            onSynthesize={vi.fn()}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });

    // Wait for the second probe to settle: while it is in flight the pane
    // shows the loader and the button stays disabled by `loading` alone.
    await vi.waitFor(() => {
      expect(confirmButton().disabled).toBe(false);
    }, DEBOUNCE_WAIT);
    expect(screenCard()).toBeNull();
  });

  it('announces the card and ties it to the blocked confirmation', async () => {
    await renderDialog();

    expect(card().getAttribute('role')).toBe('alert');
    expect(confirmButton().getAttribute('aria-describedby')).toBe(
      'preview-unreadable',
    );
  });

  it('ignores a second click while the report is being prepared', async () => {
    await renderDialog();
    let resolveSave: (path: string) => void = () => {};
    savePreviewSourceMock.mockReturnValueOnce(
      new Promise<string>((resolve) => {
        resolveSave = resolve;
      }),
    );
    const item = buttonWithText('Скопировать промпт ошибки');

    act(() => {
      item.click();
    });
    await vi.waitFor(() => {
      expect(item.disabled).toBe(true);
    }, DEBOUNCE_WAIT);
    act(() => {
      item.click();
    });
    resolveSave('/tmp/bug-reports/2026-12-11T16-00-01.txt');
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(savePreviewSourceMock).toHaveBeenCalledTimes(1);
    expect(item.disabled).toBe(false);
  });
});

describe('PreviewDialog synchronized scrolling', () => {
  let host: HTMLDivElement;
  let root: Root;
  const longText = Array.from({ length: 80 }, (_, i) => 'Строка ' + i).join('\n');
  const wait = { timeout: 3000, interval: 50 };

  beforeEach(() => {
    previewNormalize.mockReset().mockResolvedValue({ normalized: longText, unreadable: null });
    useLocaleStore.setState({ locale: 'ru' });
    host = document.createElement('div');
    document.body.appendChild(host);
    root = createRoot(host);
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
  });

  async function panes(): Promise<readonly [HTMLPreElement, HTMLPreElement]> {
    act(() => {
      root.render(
        <MantineProvider>
          <PreviewDialog
            text={longText}
            opened
            onSynthesize={vi.fn()}
            onCancel={vi.fn()}
          />
        </MantineProvider>,
      );
    });
    await vi.waitFor(() => {
      expect(document.querySelectorAll('pre').length).toBe(2);
    }, wait);
    const [left, right] = Array.from(document.querySelectorAll('pre'));
    Object.defineProperty(left, 'scrollHeight', { configurable: true, value: 2000 });
    Object.defineProperty(left, 'clientHeight', { configurable: true, value: 1000 });
    Object.defineProperty(right, 'scrollHeight', { configurable: true, value: 1600 });
    Object.defineProperty(right, 'clientHeight', { configurable: true, value: 1000 });
    return [left, right];
  }

  function enableSync(): void {
    const checkboxLabel = Array.from(document.querySelectorAll('label')).find((l) =>
      l.textContent?.includes('Синхронный скроллинг'),
    );
    expect(checkboxLabel, 'sync checkbox rendered').toBeTruthy();
    act(() => checkboxLabel!.click());
  }

  async function panesWithSync(): Promise<readonly [HTMLPreElement, HTMLPreElement]> {
    const rendered = await panes();
    enableSync();
    return rendered;
  }

  it('aligns the right pane to the left position as soon as sync is enabled', async () => {
    const [left, right] = await panes();
    act(() => {
      left.scrollTop = 500;
      left.dispatchEvent(new Event('scroll'));
    });
    expect(left.scrollTop).toBe(500);
    expect(right.scrollTop).toBe(0);

    enableSync();

    expect(right.scrollTop).toBeCloseTo(300, 0);
    // The programmatic write must not echo back and move the left pane.
    act(() => {
      right.dispatchEvent(new Event('scroll'));
    });
    expect(left.scrollTop).toBe(500);
  });

  it('mirrors consecutive scrolls in one frame and ignores the echo', async () => {
    const [left, right] = await panesWithSync();
    act(() => {
      left.scrollTop = 500;
      left.dispatchEvent(new Event('scroll'));
      // A second wheel event in the same frame must not be swallowed by a
      // timing-based ping-pong guard (previously syncingRef stayed true).
      left.scrollTop = 800;
      left.dispatchEvent(new Event('scroll'));
    });
    expect(right.scrollTop).toBeCloseTo(480, 0);

    act(() => {
      right.dispatchEvent(new Event('scroll'));
    });
    expect(left.scrollTop).toBe(800);
  });

  it('mirrors consecutive scrolls from the normalized pane too', async () => {
    const [left, right] = await panesWithSync();
    act(() => {
      right.scrollTop = 300;
      right.dispatchEvent(new Event('scroll'));
      right.scrollTop = 600;
      right.dispatchEvent(new Event('scroll'));
    });
    expect(left.scrollTop).toBeCloseTo(1000, 0);
    act(() => {
      left.dispatchEvent(new Event('scroll'));
    });
    expect(right.scrollTop).toBe(600);
  });

  it('resyncs when the receiver moved before the echo arrived', async () => {
    const [left, right] = await panesWithSync();
    act(() => {
      left.scrollTop = 500;
      left.dispatchEvent(new Event('scroll'));
      // The receiver was scrolled elsewhere before its echo event arrived:
      // the stale marker must not swallow that genuine scroll.
      right.scrollTop = 900;
      right.dispatchEvent(new Event('scroll'));
    });
    expect(left.scrollTop).toBeCloseTo(1500, 0);
  });
});


