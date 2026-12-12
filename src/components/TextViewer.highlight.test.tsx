// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { MantineProvider } from '@mantine/core';
import { makeTextEntry } from '../test/factories';

type Handler = (payload: unknown) => void;

const { handlers } = vi.hoisted(() => ({
  handlers: {
    started: [] as Handler[],
    position: [] as Handler[],
    stopped: [] as Handler[],
    finished: [] as Handler[],
    paused: [] as Handler[],
  },
}));

const TIMESTAMPS = [
  { word: 'один', start: 0, end: 0.5, original_pos: [0, 4] },
  { word: 'два', start: 0.5, end: 1, original_pos: [5, 8] },
  { word: 'три', start: 1, end: 1.5, original_pos: [9, 12] },
];

vi.mock('../lib/tauri', () => ({
  commands: {
    getTimestamps: vi.fn(() => Promise.resolve(TIMESTAMPS)),
    setEntryDisplayMode: vi.fn(() => Promise.resolve()),
  },
  events: {
    playbackStarted: vi.fn((cb: Handler) => {
      handlers.started.push(cb);
      return Promise.resolve(() => {});
    }),
    playbackPosition: vi.fn((cb: Handler) => {
      handlers.position.push(cb);
      return Promise.resolve(() => {});
    }),
    playbackStopped: vi.fn((cb: Handler) => {
      handlers.stopped.push(cb);
      return Promise.resolve(() => {});
    }),
    playbackFinished: vi.fn((cb: Handler) => {
      handlers.finished.push(cb);
      return Promise.resolve(() => {});
    }),
    playbackPaused: vi.fn((cb: Handler) => {
      handlers.paused.push(cb);
      return Promise.resolve(() => {});
    }),
  },
}));
vi.mock('../lib/mermaid', () => ({
  renderMermaidIn: vi.fn(() => Promise.resolve()),
}));
vi.mock('../lib/viewerCopy', () => ({ copyLinkAddress: vi.fn() }));

import { HIGHLIGHT_NAME } from '../lib/wordHighlight';
import { TextViewer } from './TextViewer';

/** Ranges of the single registry entry the viewer paints. */
function paintedRanges(): Range[] {
  const highlight = CSS.highlights.get(HIGHLIGHT_NAME) as unknown as
    | { ranges: Range[] }
    | undefined;
  return highlight?.ranges ?? [];
}

describe('TextViewer word highlight', () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    host = document.createElement('div');
    document.body.appendChild(host);
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
    handlers.started.length = 0;
    handlers.position.length = 0;
    handlers.stopped.length = 0;
    handlers.finished.length = 0;
    handlers.paused.length = 0;
  });

  async function renderViewer(): Promise<void> {
    const entry = makeTextEntry({
      original_text: 'один два три',
      format: 'plain',
    });
    root = createRoot(host);
    await act(async () => {
      root.render(
        <MantineProvider>
          <TextViewer entry={entry} />
        </MantineProvider>,
      );
      await Promise.resolve();
    });
    // Let the playback event subscriptions land.
    await act(() => Promise.resolve());
  }

  async function emitStarted(): Promise<void> {
    await act(async () => {
      handlers.started.forEach((cb) =>
        cb({ entry_id: 'entry-1', duration_sec: 1.5 }),
      );
      await Promise.resolve();
    });
    await act(() => Promise.resolve());
  }

  async function emitPosition(positionSec: number): Promise<void> {
    await act(async () => {
      handlers.position.forEach((cb) =>
        cb({ position_sec: positionSec, entry_id: 'entry-1', duration_sec: 1.5 }),
      );
      await Promise.resolve();
    });
  }

  it('paints the active word through the registry without touching the DOM', async () => {
    await renderViewer();
    await emitStarted();

    const content = host.querySelector('[data-orig-start]')?.parentElement;
    expect(content).toBeTruthy();
    const mutations: MutationRecord[] = [];
    const observer = new MutationObserver((records) => mutations.push(...records));
    observer.observe(content as Node, {
      childList: true,
      characterData: true,
      subtree: true,
      attributes: true,
    });

    await emitPosition(0.1);
    expect(paintedRanges().map((range) => range.toString())).toEqual(['один']);
    await emitPosition(0.6);
    expect(paintedRanges().map((range) => range.toString())).toEqual(['два']);
    observer.disconnect();
    expect(mutations).toHaveLength(0);
  });

  it('leaves no stale mark when playback resumes on a different word', async () => {
    await renderViewer();
    await emitStarted();
    await emitPosition(0.1);
    expect(paintedRanges().map((range) => range.toString())).toEqual(['один']);

    // Resume re-emits playback_started even though the entry did not change.
    await emitStarted();
    // The handler itself must drop the paint: without this the painted range
    // from the pause would survive until the next position event replaces it.
    expect(CSS.highlights.has(HIGHLIGHT_NAME)).toBe(false);
    await emitPosition(0.6);

    expect(paintedRanges().map((range) => range.toString())).toEqual(['два']);
  });

  it('paints through the class fallback and leaves no stale mark on resume', async () => {
    const registry = (CSS as unknown as { highlights?: unknown }).highlights;
    const HighlightCtor = (globalThis as { Highlight?: unknown }).Highlight;
    delete (CSS as unknown as { highlights?: unknown }).highlights;
    delete (globalThis as { Highlight?: unknown }).Highlight;
    try {
      await renderViewer();
      await emitStarted();
      await emitPosition(0.1);
      expect(host.querySelectorAll('.word-highlight')).toHaveLength(1);

      await emitStarted();
      expect(host.querySelectorAll('.word-highlight')).toHaveLength(0);
      await emitPosition(0.6);
      expect(host.querySelectorAll('.word-highlight')).toHaveLength(1);
    } finally {
      (CSS as unknown as { highlights?: unknown }).highlights = registry;
      (globalThis as { Highlight?: unknown }).Highlight = HighlightCtor;
    }
  });

  it('drops the paint when playback stops', async () => {
    await renderViewer();
    await emitStarted();
    await emitPosition(0.1);
    expect(CSS.highlights.has(HIGHLIGHT_NAME)).toBe(true);

    await act(async () => {
      handlers.stopped.forEach((cb) => cb(undefined));
      await Promise.resolve();
    });

    expect(CSS.highlights.has(HIGHLIGHT_NAME)).toBe(false);
  });
});
