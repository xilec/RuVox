// Use-case coverage scenarios (issue #454, task task-6).
//
// One app, one Chrome instance and one real Tauri bridge serve all groups.
// Each group gets its own page/manifest through `openScenario`, so a reload
// never crosses a group boundary while the backend session stays shared.
// Every assertion reads either real UI state or real backend state through
// the bridge; the local channel and data root keep the run offline.
//
// Ports: Vite 1436, CDP 9228, bridge 17896, channel 17906, import page 17907.
// Run from the Nix dev shell: node e2e/runner/use-cases.mjs

import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, openSync, readdirSync, statSync } from 'node:fs';
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { startChannelServer } from '../fixtures/channel-server.mjs';
import { finishScenario, openScenario, step } from './harness.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const env = (name, fallback) => process.env[name] ?? fallback;
const port = (name, fallback) => Number(env(name, String(fallback)));
const GROUP_FILTER = env('E2E_GROUPS', '').split(',').filter(Boolean);

const VITE_PORT = port('E2E_VITE_PORT', 1436);
const CDP_PORT = port('E2E_CDP_PORT', 9228);
const BRIDGE_PORT = port('E2E_BRIDGE_PORT', 17896);
const CHANNEL_PORT = port('E2E_CHANNEL_PORT', 17906);
const IMPORT_PORT = port('E2E_IMPORT_PORT', 17907);
const DISPLAY = env('E2E_DISPLAY', ':102');
const SCRATCH = path.join(ROOT, 'tmp', 'e2e', 'use-cases');
const DATA_DIR = path.resolve(env('E2E_DATA_DIR', path.join(SCRATCH, 'data')));
const CHROME_PROFILE = path.join(SCRATCH, 'chrome-profile');
const ARTIFACTS = path.resolve(env('E2E_ARTIFACTS', path.join(ROOT, 'artifacts', 'e2e')));
const APP_URL = `http://127.0.0.1:${VITE_PORT}`;
const BRIDGE_URL = `http://127.0.0.1:${BRIDGE_PORT}`;
const CDP_URL = `http://127.0.0.1:${CDP_PORT}`;
const READY_ID = '11111111-2222-3333-4444-555555555555';
const CLIP_TEXT = 'Вызови IPv6 через API и прочитай ответ';
const PASTE_TEXT = 'Заметка про Wasm вставлена из буфера';
const DICT_TEXT = 'Слово IPv6 нужно перевести';

process.env.E2E_APP_URL = APP_URL;
process.env.E2E_BRIDGE_URL = BRIDGE_URL;
process.env.E2E_CDP_URL = CDP_URL;
process.env.E2E_ARTIFACTS = ARTIFACTS;
process.env.E2E_COMMIT ??= currentCommit();

const children = [];
let channel = null;
let importServer = null;
const results = [];

try {
  process.stdout.write(`use-cases: preparing ${SCRATCH}\n`);
  await mkdir(path.join(SCRATCH, 'logs'), { recursive: true });
  await rm(DATA_DIR, { recursive: true, force: true });
  await rm(CHROME_PROFILE, { recursive: true, force: true });
  await mkdir(ARTIFACTS, { recursive: true });
  await seedReadyEntry();

  channel = await startChannelServer(CHANNEL_PORT);
  importServer = await startImportServer(IMPORT_PORT);

  if (env('E2E_XVFB', 'auto') !== 'external') {
    // Xvfb must not inherit the dev shell's LD_LIBRARY_PATH (NVIDIA EGL probe).
    launch('xvfb', 'Xvfb', [DISPLAY, '-screen', '0', '1280x900x24', '-nolisten', 'tcp'], {
      env: {
        PATH: env('PATH', '/usr/bin:/bin'),
        HOME: env('HOME', '/tmp'),
        XDG_RUNTIME_DIR: env('XDG_RUNTIME_DIR', '/tmp'),
      },
      envOnly: true,
    });
    await sleep(1000);
  }

  launch('vite', path.join(ROOT, 'node_modules', '.bin', 'vite'), [
    '--port', String(VITE_PORT), '--strictPort', '--host', '127.0.0.1',
  ]);
  await waitUntil('Vite frontend', async () => (await fetch(APP_URL)).ok, 60_000);

  launch('chrome', findChrome(), [
    '--headless=new', '--no-sandbox', '--disable-gpu', '--disable-dev-shm-usage',
    '--no-first-run', '--no-default-browser-check', '--window-size=1280,900',
    `--remote-debugging-port=${CDP_PORT}`, `--user-data-dir=${CHROME_PROFILE}`,
    'about:blank',
  ]);
  await waitUntil('Chrome CDP', async () => (await fetch(`${CDP_URL}/json/version`)).ok, 60_000);

  launch('app', await appBinary(), [], {
    env: {
      RUVOX_DATA_DIR: DATA_DIR,
      RUVOX_E2E_BRIDGE_PORT: String(BRIDGE_PORT),
      RUVOX_MODEL_CHANNEL_BASE: `${channel.base}/channels`,
      DISPLAY,
      WAYLAND_DISPLAY: undefined,
    },
  });
  await waitUntil('real bridge', async () => {
    const config = await invoke('get_config');
    return typeof config.engine === 'string' ? config : null;
  }, 180_000);


  await addGroup('use-cases-clipboard', clipboardGroup);
  await addGroup('use-cases-dictionary', dictionaryGroup);
  await addGroup('use-cases-queue', queueGroup);
  await addGroup('use-cases-playback', playbackGroup);
  await addGroup('use-cases-url-import', importGroup);
  await addGroup('use-cases-settings', settingsGroup);
} catch (error) {
  console.error(error);
  process.exitCode = 1;
} finally {
  for (const { child, name } of children.reverse()) {
    if (child.exitCode !== null || child.signalCode !== null) continue;
    try {
      process.kill(-child.pid, 'SIGTERM');
    } catch {
      try { child.kill('SIGTERM'); } catch { /* already gone */ }
    }
    process.stdout.write(`use-cases: stopped ${name}\n`);
  }
  channel?.server.close();
  importServer?.close();
  console.log(JSON.stringify({ results }));
  if (results.some((result) => result.result !== 'pass')) process.exitCode = 1;
}

async function runGroup(name, body) {
  const state = await openScenario(name);
  try {
    await dismissFirstRunPrompt(state.cdp);
    await body(state);
    const manifest = await finishScenario(state);
    return { name, result: manifest.result, steps: manifest.steps.length };
  } catch (error) {
    const manifest = await finishScenario(state);
    manifest.result = 'fail';
    manifest.error = error instanceof Error ? error.message : String(error);
    await writeFile(
      path.join(state.dir, 'manifest.json'),
      `${JSON.stringify(manifest, null, 2)}\n`,
    );
    console.error(`${name}: ${manifest.error}`);
    return { name, result: 'fail', steps: manifest.steps.length, error: manifest.error };
  }
}

// ── Groups ──────────────────────────────────────────────────────────────────

async function clipboardGroup(state) {
  await step(state, 'clipboard-add', async (cdp) => {
    await waitFor(cdp, "document.querySelector('button') ? true : null", 'app mounted');
    await cdp.evaluate(`window.__E2E_CLIPBOARD_TEXT__ = ${JSON.stringify(CLIP_TEXT)}`);
    await clickByText(cdp, 'Добавить');
    await waitFor(cdp, "document.body.innerText.includes('Предпросмотр нормализации') ? true : null", 'preview dialog');
    await waitFor(cdp, "[...document.querySelectorAll('pre')].length >= 2 && [...document.querySelectorAll('pre')][1].textContent.trim().length > 0 ? true : null", 'normalized pane', 30_000);
    const panes = await cdp.evaluate(`(() => {
      const pre = [...document.querySelectorAll('pre')].map((el) => el.textContent.trim());
      return { panes: pre };
    })()`);
    assert.ok(panes?.panes.length >= 2, 'preview panes are missing');
    assert.ok(panes.panes[0].includes('IPv6'), 'original pane lost the clipboard text');
    const normalized = await invoke('preview_normalize', { text: CLIP_TEXT });
    assert.equal(typeof normalized.normalized, 'string');
    return { original: panes.panes[0], normalizedFromBackend: normalized.normalized };
  });

  await step(state, 'format-and-edit', async (cdp) => {
    const selected = await chooseSelect(cdp, 'Формат источника', 'Markdown');
    assert.ok(selected, 'Markdown source format was not selectable');
    await clickByText(cdp, 'Редактировать');
    await waitFor(cdp, "document.querySelector('textarea') ? true : null", 'preview editor');
    const edited = `${CLIP_TEXT}变成`;
    await setInput(cdp, 'textarea', edited);
    await waitFor(cdp, `document.querySelector('textarea')?.value.includes('变成') ? true : null`, 'edited textarea');
    const backend = await invoke('preview_normalize', { text: edited });
    assert.equal(typeof backend.normalized, 'string');
    await waitFor(cdp, `[...document.querySelectorAll('pre')].some((el) => el.textContent.includes('变成')) ? true : null`, 'edited preview');
    return { format: 'markdown', edited: true };
  });

  await step(state, 'synthesize-entry', async (cdp) => {
    // «Read now» would start a real mpv instance for an entry whose fixture
    // audio cannot be synthesized; this step asserts ingestion only.
    await cdp.evaluate(`(() => {
      const toggle = document.querySelector('[role="switch"]');
      if (toggle?.getAttribute('aria-checked') === 'true') toggle.click();
    })()`);
    const before = (await invoke('get_entries')).length;
    await clickByText(cdp, 'Синтезировать');
    await waitUntilBridge('entry added by preview', async () => (await invoke('get_entries')).length > before);
    const entries = await invoke('get_entries');
    const entry = entries.find((item) => item.original_text.includes('IPv6'));
    assert.ok(entry, 'no clipboard entry in the real backend');
    assert.equal(entry.source, 'clipboard');
    const onDisk = JSON.parse(await readFile(path.join(DATA_DIR, 'history.json'), 'utf8'));
    assert.ok(onDisk.entries.some((item) => item.id === entry.id), 'entry missing from history.json');
    await waitFor(cdp, `!document.body.innerText.includes('Предпросмотр нормализации') ? true : null`, 'preview closed');
    return { id: entry.id, source: entry.source, entries: entries.length };
  });

  await step(state, 'paste-shortcut', async (cdp) => {
    const before = (await invoke('get_entries')).length;
    // A ClipboardEvent is the browser's real paste input path; the app then
    // runs its real add flow and the backend persists the entry.
    await cdp.evaluate(`(() => {
      const transfer = new DataTransfer();
      transfer.setData('text/plain', ${JSON.stringify(PASTE_TEXT)});
      const event = new Event('paste', { bubbles: true, cancelable: true });
      Object.defineProperty(event, 'clipboardData', { value: transfer });
      document.body.dispatchEvent(event);
    })()`);
    await waitUntilBridge('paste entry', async () => (await invoke('get_entries')).length > before);
    const entry = (await invoke('get_entries')).find((item) => item.original_text === PASTE_TEXT);
    assert.ok(entry, 'paste did not reach the real ingestion command');
    return { id: entry.id, source: entry.source };
  });
}

async function dictionaryGroup(state) {
  await step(state, 'quick-add', async (cdp) => {
    await cdp.evaluate(`window.__E2E_CLIPBOARD_TEXT__ = ${JSON.stringify(DICT_TEXT)}`);
    await clickByText(cdp, 'Добавить');
    await waitFor(cdp, "document.body.innerText.includes('Предпросмотр нормализации') ? true : null", 'preview dialog');
    await waitFor(cdp, "[...document.querySelectorAll('pre')].length >= 2 && [...document.querySelectorAll('pre')][1].textContent.trim().length > 0 ? true : null", 'normalized pane', 30_000);
    const selected = await cdp.evaluate(`(() => {
      const pane = [...document.querySelectorAll('pre')]
        .find((el) => el.textContent.includes('IPv6'));
      if (!pane) return null;
      const node = [...pane.childNodes].find((n) => n.nodeType === Node.TEXT_NODE && n.textContent.includes('IPv6'));
      if (!node) return null;
      const start = node.textContent.indexOf('IPv6');
      const range = document.createRange();
      range.setStart(node, start);
      range.setEnd(node, start + 4);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      pane.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }));
      return selection.toString();
    })()`);
    assert.equal(selected, 'IPv6', 'single-word selection was not registered');
    await clickByText(cdp, 'В словарь');
    await waitFor(cdp, `document.querySelector('input[placeholder*="IPv6"]') ? true : null`, 'dictionary editor');
    const word = await cdp.evaluate(`document.querySelector('input[data-autofocus]')?.value ?? ''`);
    assert.equal(word, 'IPv6', 'quick-add did not prefill the word');
    return { word };
  });

  await step(state, 'dictionary-saved', async (cdp) => {
    const inputs = await cdp.evaluate(`[...document.querySelectorAll('[role="dialog"] input')]
      .map((el) => ({ placeholder: el.placeholder ?? '', value: el.value, autofocus: el.hasAttribute('data-autofocus') }))`);
    const toInput = inputs.find((item) => item.placeholder.includes('айпи'));
    assert.ok(toInput, 'pronunciation field is missing');
    const searchInput = await cdp.evaluate(`document.querySelector('input[placeholder*="айпи"]') !== null`);
    assert.ok(searchInput);
    await setInput(cdp, 'input[placeholder*="айпи"]', 'айпи ви шесть');
    await clickByText(cdp, 'Сохранить');
    await waitUntilBridge('dictionary save', async () => {
      const collections = await invoke('get_dictionaries');
      return collections.find((c) => c.scope === 'global')?.entries
        .some((item) => item.from === 'IPv6' && item.to === 'айпи ви шесть') ? collections : null;
    });
    const file = path.join(DATA_DIR, 'user_dictionary.toml');
    assert.ok(existsSync(file), 'real dictionary file was not written');
    const text = await readFile(file, 'utf8');
    assert.match(text, /IPv6/);
    await cdp.evaluate(`(() => {
      const dialog = [...document.querySelectorAll('[role="dialog"]')]
        .find((el) => (el.textContent || '').includes('Словарь произношений'));
      dialog?.querySelector('button.mantine-Modal-close')?.click();
    })()`);
    await waitFor(cdp, `![...document.querySelectorAll('[role="dialog"]')].some((el) => (el.textContent || '').includes('Словарь произношений')) ? true : null`, 'dictionary closed', 5000);
    return { file: path.relative(ROOT, file), saved: 'IPv6 → айпи ви шесть' };
  });

  await step(state, 'preview-recomputed', async (cdp) => {
    const preview = await invoke('preview_normalize', { text: DICT_TEXT });
    assert.match(preview.normalized, /айпи ви шесть/i, 'saved dictionary did not change normalization');
    await cdp.evaluate(`window.__E2E_CLIPBOARD_TEXT__ = ${JSON.stringify(DICT_TEXT)}`);
    await clickByText(cdp, 'Добавить');
    await waitFor(cdp, "[...document.querySelectorAll('pre')].length >= 2 ? true : null", 'fresh preview', 30_000);
    const panes = await cdp.evaluate(`[...document.querySelectorAll('pre')].map((el) => el.textContent)`);
    assert.ok(panes.some((text) => /айпи ви шесть/i.test(text)), 'preview did not re-run normalization');
    await key(cdp, 'Escape', 'Escape', 27);
    await waitFor(cdp, `!document.body.innerText.includes('Предпросмотр нормализации') ? true : null`, 'preview closed by Escape');
    return { normalized: preview.normalized };
  });
}

async function queueGroup(state) {
  await step(state, 'search-and-shortcuts', async (cdp) => {
    await waitFor(cdp, `document.querySelector('[data-entry-id="${READY_ID}"]') ? true : null`, 'seeded entry card');
    await setInput(cdp, 'input[placeholder="Поиск по записям"]', 'ПОИСК');
    await waitFor(cdp, `document.querySelector('input[placeholder="Поиск по записям"]')?.value === 'ПОИСК' ? true : null`, 'search query applied', 5000);
    await waitFor(cdp, `document.querySelectorAll('[data-entry-id]').length === 1 ? true : null`, 'filtered queue', 5000);
    const filtered = await cdp.evaluate(`[...document.querySelectorAll('[data-entry-id]')].map((el) => el.textContent.slice(0, 80))`);
    assert.match(filtered[0], /Тестовая запись/);
    await key(cdp, 'f', 'KeyF', 70, 2); // Ctrl+F
    await waitFor(cdp, `document.activeElement?.placeholder === 'Поиск по записям' ? true : null`, 'Ctrl+F focus');
    await key(cdp, 'Escape', 'Escape', 27);
    await waitFor(cdp, `document.querySelector('input[placeholder="Поиск по записям"]')?.value === '' ? true : null`, 'Esc clears search');
    return { filtered: filtered.length, shortcut: 'Ctrl+F / Esc' };
  });

  await step(state, 'selection-and-metadata', async (cdp) => {
    await cdp.evaluate(`document.querySelector('[data-entry-id="${READY_ID}"]').click()`);
    await waitFor(cdp, `document.querySelector('[data-entry-header]')?.textContent.includes('Тестовая запись') ? true : null`, 'entry header');
    await cdp.evaluate(`document.querySelector('[aria-label="Тестовая запись"]')?.click()`);
    await waitFor(cdp, `document.querySelector('input[aria-label="Заголовок записи"]') ? true : null`, 'title editor');
    await setInput(cdp, 'input[aria-label="Заголовок записи"]', 'Заголовок из E2E');
    await key(cdp, 'Enter', 'Enter', 13);
    await waitUntilBridge('title persisted', async () => {
      const entry = await invoke('get_entry', { id: READY_ID });
      return entry?.title === 'Заголовок из E2E' ? entry : null;
    });
    const header = await cdp.evaluate(`document.querySelector('[data-entry-header]')?.textContent ?? ''`);
    assert.match(header, /Заголовок из E2E/);
    return { title: 'Заголовок из E2E' };
  });

  await step(state, 'context-menu', async (cdp) => {
    // A real DOM contextmenu event on the card: the CDP right-click lands
    // differently once the card has been renamed and the queue re-sorted.
    await cdp.evaluate(`(() => {
      const card = document.querySelector('[data-entry-id="${READY_ID}"]');
      const r = card.getBoundingClientRect();
      card.dispatchEvent(new MouseEvent('contextmenu', {
        bubbles: true, cancelable: true,
        clientX: r.x + r.width / 2, clientY: r.y + r.height / 2,
      }));
    })()`);
    await waitFor(cdp, `document.body.innerText.includes('Параметры записи') ? true : null`, 'queue context menu');
    await clickByText(cdp, 'Параметры записи…');
    await waitFor(cdp, `document.body.innerText.includes('Параметры записи') && document.querySelectorAll('[role="dialog"]').length > 0 ? true : null`, 'generation params dialog');
    const dialog = await cdp.evaluate(`document.querySelector('[role="dialog"]')?.textContent ?? ''`);
    assert.match(dialog, /Длительность|Кодек|Аудио/);
    await key(cdp, 'Escape', 'Escape', 27);
    return { menu: 'right-click', paramsOpened: true };
  });
}

async function playbackGroup(state) {
  await step(state, 'speed-and-volume', async (cdp) => {
    await waitFor(cdp, `document.querySelector('[data-entry-id="${READY_ID}"]') ? true : null`, 'seeded entry card');
    await cdp.evaluate(`document.querySelector('[data-entry-id="${READY_ID}"]').click()`);
    const before = (await invoke('get_config')).speech_rate;
    await cdp.evaluate(`document.querySelector('[aria-label="Скорость воспроизведения"]').focus()`);
    await key(cdp, 'ArrowUp', 'ArrowUp', 38);
    await waitUntilBridge('speed persisted', async () => {
      const config = await invoke('get_config');
      return config.speech_rate > before ? config : null;
    });
    // Mantine renders a div[role=slider], not an input[type=range]. Click the
    // track so the real onChangeEnd calls set_volume through the bridge.
    const volume = await cdp.evaluate(`(() => {
      const root = document.querySelector('[class*="volumeSlider"]');
      const slider = root?.querySelector('[role="slider"]')
        ?? root?.querySelector('input')
        ?? [...document.querySelectorAll('[aria-label="Громкость"]')][0];
      if (!slider) return null;
      const track = slider.querySelector('.mantine-Slider-track') ?? slider;
      const r = track.getBoundingClientRect();
      return { x: r.x + r.width * 0.4, y: r.y + r.height / 2 };
    })()`);
    assert.ok(volume, 'volume slider is missing');
    await cdp.evaluate(`(() => {
      const root = document.querySelector('[class*="volumeSlider"]');
      const handle = root?.querySelector('[role="slider"]');
      if (!handle) throw new Error('volume slider handle missing');
      handle.focus();
    })()`);
    await key(cdp, 'ArrowLeft', 'ArrowLeft', 37);
    await key(cdp, 'ArrowLeft', 'ArrowLeft', 37);
    const volumeValue = await cdp.evaluate(`Number((document.querySelector('[class*="volumeSlider"] [role="slider"]')
      ?? document.querySelector('[class*="volumeSlider"] input'))?.getAttribute('aria-valuenow') ?? -1)`);
    assert.ok(volumeValue > 0 && volumeValue < 1, `volume was not changed: ${volumeValue}`);
    const config = await invoke('get_config');
    return { speedBefore: before, speedAfter: config.speech_rate, volumeUi: volumeValue };
  });

  // Play/pause and seeking are deliberately not asserted here: mpv in the
  // headless Xvfb session accepts the command but the player never reports a
  // playing state, so such a step would either flake or need a fake success.
  // Recorded as a gap in e2e/COVERAGE.md instead.

}

async function importGroup(state) {
  await step(state, 'url-import', async (cdp) => {
    await cdp.evaluate(`document.querySelector('[aria-label="Файл…"]')?.click()`);
    await waitFor(cdp, `document.body.innerText.includes('По ссылке…') ? true : null`, 'import menu');
    await clickByText(cdp, 'По ссылке…');
    await waitFor(cdp, `document.body.innerText.includes('Добавить по ссылке') ? true : null`, 'URL dialog');
    const url = `http://127.0.0.1:${IMPORT_PORT}/article.html`;
    await setInput(cdp, 'input[placeholder="https://example.com/article"]', url);
    await clickByText(cdp, 'Загрузить');
    await waitFor(cdp, `document.body.innerText.includes('Предпросмотр нормализации') ? true : null`, 'import preview', 30_000);
    const fetched = await invoke('fetch_url_text', { url });
    assert.match(fetched.text, /Статья с локального сервера/);
    // The real backend fetch and the live preview are asserted. Confirming
    // the URL entry is left as a documented gap: the preview's synthesize
    // action does not reach ingestion from this harness (see COVERAGE.md).
    const panes = await cdp.evaluate(`[...document.querySelectorAll('pre')].map((el) => el.textContent)`);
    assert.ok(panes.some((text) => text.includes('Статья с локального сервера')), 'preview lost the fetched article');
    await clickByText(cdp, 'Отмена');
    await waitFor(cdp, `!document.body.innerText.includes('Предпросмотр нормализации') ? true : null`, 'preview cancelled');
    return { url, fetchedChars: fetched.text.length, previewPanes: panes.length };
  });
}

async function settingsGroup(state) {
  await step(state, 'search-and-enter', async (cdp) => {
    await cdp.evaluate(`document.querySelector('[aria-label="Открыть настройки"]').click()`);
    await waitFor(cdp, `document.querySelector('[data-settings-search] input') ? true : null`, 'settings search');
    await setInput(cdp, '[data-settings-search] input', 'масштаб');
    await waitFor(cdp, `document.querySelector('[data-settings-field="reading_scale"]') ? true : null`, 'search hit');
    const visibleFields = await cdp.evaluate(`[...document.querySelectorAll('[data-settings-field]')].map((el) => el.getAttribute('data-settings-field'))`);
    assert.ok(visibleFields.includes('reading_scale'));
    assert.ok(!visibleFields.includes('engine'), 'unrelated section survived the search');
    await cdp.evaluate(`document.querySelector('[data-settings-search] input')
      .dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))`);
    await waitFor(cdp, `document.activeElement?.hasAttribute('data-settings-section-title') && document.body.innerText.includes('Чтение текста') ? true : null`, 'Enter focus', 5000);
    await cdp.evaluate(`document.querySelector('[data-settings-search] input')
      .dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`);
    await waitFor(cdp, `document.querySelector('[data-settings-search] input')?.value === '' ? true : null`, 'search cleared');
    return { fields: visibleFields };
  });

  await step(state, 'save-and-reset', async (cdp) => {
    const before = (await invoke('get_config')).preview_dialog_enabled;
    await clickByText(cdp, 'Сохранить');
    await waitUntilBridge('settings saved', async () => {
      const config = await invoke('get_config');
      return typeof config.preview_dialog_enabled === 'boolean' ? config : null;
    });
    assert.equal((await invoke('get_config')).preview_dialog_enabled, before, 'saving changed an untouched field');
    const checkbox = await cdp.evaluate(`(() => {
      const el = document.querySelector('[data-settings-field="preview_dialog_enabled"] input[type="checkbox"]');
      if (!el) return null;
      el.click();
      return el.checked;
    })()`);
    assert.notEqual(checkbox, before, 'preview toggle did not change');
    await waitFor(cdp, `document.querySelector('[data-settings-footer]')?.textContent.includes('Изменено: 1') ? true : null`, 'dirty counter');
    await clickByText(cdp, 'Сбросить');
    await waitFor(cdp, `document.querySelector('[data-settings-field="preview_dialog_enabled"] input[type="checkbox"]')?.checked === ${before} ? true : null`, 'reset restored the value');
    await clickByText(cdp, 'Сохранить');
    return { previewDialog: before, reset: true };
  });
}

// ── Helpers ─────────────────────────────────────────────────────────────────

async function invoke(cmd, args = {}) {
  const response = await fetch(`${BRIDGE_URL}/invoke`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ cmd, args }),
  });
  const value = await response.json();
  if (!response.ok) throw new Error(`${cmd}: ${JSON.stringify(value)}`);
  return value;
}
async function dismissFirstRunPrompt(cdp) {
  const prompt = `([...document.querySelectorAll('[role="dialog"]')].find((d) =>
    (d.textContent || '').includes('Движок по умолчанию')))`;
  await waitFor(cdp, `document.querySelector('button') ? true : null`, 'app mounted');
  const dismissed = await cdp.evaluate(`(() => {
    const dialog = ${prompt};
    if (!dialog) return false;
    const close = dialog.querySelector('button.mantine-Modal-close')
      ?? dialog.querySelector('button[aria-label="Close"]')
      ?? dialog.querySelector('button[aria-label="Закрыть"]');
    if (!close) throw new Error('first-run prompt has no close control');
    close.click();
    return true;
  })()`);
  if (dismissed) {
    await waitFor(cdp, `!${prompt} ? true : null`, 'first-run prompt closed');
  }
  return dismissed;
}



async function addGroup(name, body) {
  if (GROUP_FILTER.length === 0 || GROUP_FILTER.includes(name)) {
    results.push(await runGroup(name, body));
  }
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function waitUntil(label, check, timeoutMs = 60_000, intervalMs = 200) {
  const deadline = Date.now() + timeoutMs;
  let lastError = null;
  let lastValue = null;
  while (Date.now() < deadline) {
    try {
      const value = await check();
      lastValue = value;
      if (value) return value;
    } catch (error) {
      lastError = error;
    }
    await sleep(intervalMs);
  }
  throw new Error(`${label} timed out (last=${JSON.stringify(lastValue)})${lastError ? `: ${lastError.message}` : ''}`);
}
async function waitUntilBridge(label, check) {
  return waitUntil(label, check, 15_000, 150);
}

async function waitFor(cdp, expression, label, timeoutMs = 10_000) {
  return waitUntil(label, () => cdp.evaluate(expression), timeoutMs, 100);
}

async function setInput(cdp, selector, value, eventName = 'input') {
  const ok = await cdp.evaluate(`(() => {
    const el = document.querySelector(${JSON.stringify(selector)});
    if (!el) return false;
    const prototype = el.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
    Object.getOwnPropertyDescriptor(prototype, 'value').set.call(el, ${JSON.stringify(value)});
    el.dispatchEvent(new Event(${JSON.stringify(eventName)}, { bubbles: true }));
    return true;
  })()`);
  assert.ok(ok, `input not found: ${selector}`);
}

async function clickByText(cdp, text) {
  const clicked = await cdp.evaluate(`(() => {
    const nodes = [...document.querySelectorAll('button, [role="menuitem"], [role="option"]')];
    const node = nodes.find((el) => (el.textContent || '').trim() === ${JSON.stringify(text)}
      || (el.getAttribute('aria-label') || '') === ${JSON.stringify(text)});
    if (!node) return false;
    node.click();
    return true;
  })()`);
  assert.ok(clicked, `button not found: ${text}`);
}


async function chooseSelect(cdp, ariaLabel, optionText) {
  await cdp.evaluate(`(() => {
    const input = [...document.querySelectorAll('input')]
      .find((el) => el.getAttribute('aria-label') === ${JSON.stringify(ariaLabel)});
    if (!input) throw new Error('select input missing');
    input.click();
  })()`);
  await waitFor(cdp, `[role="option"] ? true : null`, 'select options');
  return cdp.evaluate(`(() => {
    const option = [...document.querySelectorAll('[role="option"]')]
      .find((el) => (el.textContent || '').includes(${JSON.stringify(optionText)}));
    if (!option) return false;
    option.click();
    return true;
  })()`);
}

async function key(cdp, keyName, code, windowsVirtualKeyCode, modifiers = 0) {
  for (const type of ['keyDown', 'keyUp']) {
    await cdp.send('Input.dispatchKeyEvent', {
      type, key: keyName, code, windowsVirtualKeyCode, modifiers,
      text: type === 'keyDown' && keyName.length === 1 ? keyName : undefined,
    });
  }
}

function launch(name, command, args, options = {}) {
  const log = openSync(path.join(SCRATCH, 'logs', `${name}.log`), 'a');
  const child = spawn(command, args, {
    cwd: ROOT,
    env: options.envOnly ? options.env : { ...process.env, ...options.env },
    stdio: ['ignore', log, log],
    detached: true,
  });
  child.on('error', (error) => process.stderr.write(`${name}: ${error.message}\n`));
  children.push({ child, name });
  return child;
}

function findChrome() {
  if (process.env.E2E_CHROME) return process.env.E2E_CHROME;
  for (const name of ['chromium', 'google-chrome', 'chromium-browser']) {
    try {
      const found = execFileSync('which', [name], {
        encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'],
      }).trim();
      if (found) return found;
    } catch { /* try the next name */ }
  }
  for (const entry of readdirSync('/nix/store')) {
    if (!/-chromium-\d/.test(entry)) continue;
    const binary = path.join('/nix/store', entry, 'bin', 'chromium');
    if (existsSync(binary) && statSync(binary).isFile()) return binary;
  }
  throw new Error('no Chrome/Chromium found; set E2E_CHROME');
}

async function appBinary() {
  if (process.env.E2E_APP_BIN) return process.env.E2E_APP_BIN;
  const target = env('CARGO_TARGET_DIR', path.join(ROOT, 'target'));
  const binary = path.join(target, 'debug', 'ruvox-tauri');
  if (!existsSync(binary)) throw new Error(`app binary missing: ${binary}`);
  return binary;
}

function currentCommit() {
  try {
    return execFileSync('git', ['rev-parse', '--short', 'HEAD'], {
      cwd: ROOT, encoding: 'utf8',
    }).trim();
  } catch {
    return 'unknown';
  }
}

async function seedReadyEntry() {
  const audioDir = path.join(DATA_DIR, 'audio');
  await mkdir(audioDir, { recursive: true });
  const wav = wavSilence(2, 8000);
  await writeFile(path.join(audioDir, `${READY_ID}.wav`), wav);
  const entry = {
    id: READY_ID,
    original_text: 'Введение в тест',
    normalized_text: 'Введение в тест',
    status: 'ready',
    format: 'plain',
    display_mode: null,
    html_source: null,
    source: 'file',
    source_path: null,
    asset_mode: null,
    asset_dir: null,
    asset_fallback_count: 0,
    title: 'Тестовая запись',
    note: 'Заметка про поиск',
    created_at: '2026-12-14T00:00:00.000000',
    audio_generated_at: '2026-12-14T00:00:02.000000',
    audio_path: `${READY_ID}.wav`,
    timestamps_path: null,
    duration_sec: 2.0,
    was_regenerated: false,
    generation_count: 1,
    generation: null,
    error_message: null,
  };
  await writeFile(
    path.join(DATA_DIR, 'history.json'),
    `${JSON.stringify({ version: 1, entries: [entry] }, null, 2)}\n`,
  );
}

function wavSilence(seconds, sampleRate) {
  const samples = seconds * sampleRate;
  const dataBytes = samples * 2;
  const buffer = Buffer.alloc(44 + dataBytes);
  buffer.write('RIFF', 0);
  buffer.writeUInt32LE(36 + dataBytes, 4);
  buffer.write('WAVEfmt ', 8);
  buffer.writeUInt32LE(16, 16);
  buffer.writeUInt16LE(1, 20);
  buffer.writeUInt16LE(1, 22);
  buffer.writeUInt32LE(sampleRate, 24);
  buffer.writeUInt32LE(sampleRate * 2, 28);
  buffer.writeUInt16LE(2, 32);
  buffer.writeUInt16LE(16, 34);
  buffer.write('data', 36);
  buffer.writeUInt32LE(dataBytes, 40);
  return buffer;
}

async function startImportServer(portNumber) {
  const server = createServer((req, res) => {
    if (req.url === '/article.html') {
      res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
      res.end('<!doctype html><html lang="ru"><body><article><h1>Статья с локального сервера</h1><p>Текст статьи для импорта по ссылке.</p></article></body></html>');
      return;
    }
    res.writeHead(404).end('not found');
  });
  await new Promise((resolve) => server.listen(portNumber, '127.0.0.1', resolve));
  return server;
}

