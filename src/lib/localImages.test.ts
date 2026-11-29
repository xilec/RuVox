// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from 'vitest';

const { readLocalImage } = vi.hoisted(() => ({ readLocalImage: vi.fn() }));
vi.mock('./tauri', () => ({ commands: { readLocalImage } }));

import {
  clearLocalImageCache,
  isLocalImageSrc,
  resolveLocalImages,
} from './localImages';

beforeEach(() => {
  vi.clearAllMocks();
  clearLocalImageCache();
  readLocalImage.mockResolvedValue('data:image/png;base64,AA');
});

describe('isLocalImageSrc', () => {
  it('accepts document-relative paths', () => {
    expect(isLocalImageSrc('maps/map.png')).toBe(true);
    expect(isLocalImageSrc('./charts/a.webp')).toBe(true);
  });

  it('rejects remote and inline sources', () => {
    for (const src of [
      'https://example.com/a.png',
      '//example.com/a.png',
      'data:image/png;base64,AA',
      'blob:http://localhost/x',
      '',
    ]) {
      expect(isLocalImageSrc(src)).toBe(false);
    }
  });
});

describe('resolveLocalImages', () => {
  it('replaces relative sources with data URIs and can restore them', async () => {
    const root = document.createElement('div');
    root.innerHTML =
      '<img src="maps/map.png"><img src="https://example.com/x.png">';
    const undo = await resolveLocalImages(root, 'entry-1', () => false);

    expect(readLocalImage).toHaveBeenCalledWith('entry-1', 'maps/map.png');
    const [local, remote] = Array.from(root.querySelectorAll('img'));
    expect(local.getAttribute('src')).toBe('data:image/png;base64,AA');
    expect(local.getAttribute('data-orig-src')).toBe('maps/map.png');
    expect(remote.getAttribute('src')).toBe('https://example.com/x.png');

    undo();
    expect(local.getAttribute('src')).toBe('maps/map.png');
    expect(local.hasAttribute('data-orig-src')).toBe(false);
  });

  it('leaves the authored source when the read fails', async () => {
    readLocalImage.mockRejectedValueOnce(new Error('missing'));
    const root = document.createElement('div');
    root.innerHTML = '<img src="maps/missing.png">';

    const undo = await resolveLocalImages(root, 'entry-2', () => false);
    expect(root.querySelector('img')?.getAttribute('src')).toBe('maps/missing.png');
    undo();
  });
});

describe('cache bounds', () => {
  it('evicts old data URIs once the cache exceeds 16 MiB', async () => {
    readLocalImage.mockResolvedValue('data:image/png;base64,' + 'A'.repeat(9 * 1024 * 1024));
    const first = document.createElement('div');
    first.innerHTML = '<img src="maps/first.png">';
    await resolveLocalImages(first, 'entry-first', () => false);

    const second = document.createElement('div');
    second.innerHTML = '<img src="maps/second.png">';
    await resolveLocalImages(second, 'entry-second', () => false);

    readLocalImage.mockClear();
    const repeat = document.createElement('div');
    repeat.innerHTML = '<img src="maps/first.png">';
    await resolveLocalImages(repeat, 'entry-first', () => false);
    expect(readLocalImage).toHaveBeenCalledWith('entry-first', 'maps/first.png');
  });
});
