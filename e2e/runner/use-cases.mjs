// Use-case coverage scenarios (issue #454, task task-6).
//
// One app, one Chrome instance and one real Tauri bridge serve all groups.
// Each group gets its own page/manifest through `openScenario`, so a reload
// never crosses a group boundary while the backend session stays shared.
// Every assertion reads either real UI state or real backend state through
// the bridge; the local channel and data root keep the run offline. The
// real-synthesis group also links the installed GigaEdge bundle into the
// scratch data root, so successful synthesis is asserted against a real model.
//
// Ports: Vite 1436, CDP 9228, bridge 17896, channel 17906, import page 17907.
// Run from the Nix dev shell: node e2e/runner/use-cases.mjs

import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync } from 'node:fs';
import { lstat, mkdir, readFile, symlink, unlink, writeFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import path from 'node:path';

import { startChannelServer } from '../fixtures/channel-server.mjs';
import { defaultArtifactsRoot, env, port, ROOT } from './config.mjs';
import { dismissFirstRunPrompt, finishScenario, openScenario, step } from './harness.mjs';
import {
  bridgeInvoke,
  ensureAppBinary,
  resetDataDir,
  Services,
  startImportServer,
} from './services.mjs';
import { waitFor, waitUntil } from './wait.mjs';

const GROUP_FILTER = env('E2E_GROUPS', '').split(',').filter(Boolean);
const NAME = 'use-cases';
const VITE_PORT = port('E2E_VITE_PORT', 1436);
const CDP_PORT = port('E2E_CDP_PORT', 9228);
const BRIDGE_PORT = port('E2E_BRIDGE_PORT', 17896);
const CHANNEL_PORT = port('E2E_CHANNEL_PORT', 17906);
const IMPORT_PORT = port('E2E_IMPORT_PORT', 17907);
const DISPLAY = env('E2E_DISPLAY', ':102');
const SCRATCH = path.join(ROOT, 'tmp', 'e2e', NAME);
const DATA_DIR = path.resolve(env('E2E_DATA_DIR', path.join(SCRATCH, 'data')));
const BRIDGE_URL = `http://127.0.0.1:${BRIDGE_PORT}`;
const READY_ID = '11111111-2222-3333-4444-555555555555';
const MARKDOWN_ID = '66666666-7777-8888-9999-000000000000';
const MARKDOWN_TEXT = '# Markdown-запись\n\n**жирный** текст';
const CLIP_TEXT = 'Вызови IPv6 через API и прочитай ответ';
const PASTE_TEXT = 'Заметка про Wasm вставлена из буфера';
const GATE_TEXT = 'Проверка гейта превью';
const DICT_TEXT = 'Слово IPv6 нужно перевести';
const DICT_PRONUNCIATION = 'интернет протокол шесть';
const REAL_GROUP = 'use-cases-real-synthesis';
const REAL_TEXT = 'Проверка настоящего синтеза речи.';
const REAL_VOICE = 'voice_2';
const needsRealSynthesis = GROUP_FILTER.length === 0 || GROUP_FILTER.includes(REAL_GROUP);

process.env.E2E_APP_URL ??= `http://127.0.0.1:${VITE_PORT}`;
process.env.E2E_CDP_URL ??= `http://127.0.0.1:${CDP_PORT}`;
process.env.E2E_BRIDGE_URL ??= BRIDGE_URL;
process.env.E2E_ARTIFACTS = env('E2E_ARTIFACTS', path.resolve(defaultArtifactsRoot()));

const services = new Services({ name: NAME, scratch: SCRATCH });
services.installSignalCleanup();
const results = [];
let gigaEdgeBundlePath;
let gigaEdgeManifest;

try {
  await resetDataDir(DATA_DIR);
  if (needsRealSynthesis) {
    gigaEdgeBundlePath = await linkGigaEdgeBundle();
    gigaEdgeManifest = JSON.parse(
      await readFile(path.join(gigaEdgeBundlePath, 'manifest.json'), 'utf8'),
    );
  }
  await mkdir(path.join(SCRATCH, 'logs'), { recursive: true });
  await seedReadyEntry();

  const channel = await startChannelServer(CHANNEL_PORT);
  services.adoptServer(channel.server);
  const importServer = await startImportServer(IMPORT_PORT);
  services.adoptServer(importServer);

  await services.startXvfb(DISPLAY);
  await services.startVite(VITE_PORT);
  await services.startChrome({
    cdpPort: CDP_PORT,
    profileDir: path.join(SCRATCH, 'chrome-profile'),
  });
  const binary = await ensureAppBinary();
  await services.startApp({
    binary,
    bridgePort: BRIDGE_PORT,
    dataDir: DATA_DIR,
    display: DISPLAY,
    channelBase: `${channel.base}/channels`,
  });

  await addGroup('use-cases-clipboard', clipboardGroup, {
    title: 'Буфер обмена: добавление, формат, синтез, вставка и ошибка',
    description:
      'Добавляем текст из буфера через предпросмотр, меняем формат на Markdown и редактируем текст, запускаем реальный синтез (без бандла модели он штатно завершается ошибкой, которую и проверяет карточка), проверяем вставку через событие paste и карточку ошибки после перезагрузки.'
  });
  await addGroup('use-cases-dictionary', dictionaryGroup, {
    title: 'Словарь: быстрое добавление IPv6 из предпросмотра',
    description:
      'Выделяем слово в предпросмотре, сохраняем произношение в словарь и проверяем, что нормализация и новый предпросмотр его используют.',
  });
  await addGroup('use-cases-queue', queueGroup, {
    title: 'Очередь: поиск, заголовок, заметка, контекст и вид Markdown',
    description:
      'Проверяем фильтрацию с бейджем статуса и длительностью, Ctrl+F/Escape, переименование и заметку (карточка и шапка после перезагрузки), параметры генерации с сохранённым снимком и переключатель Markdown/исходник.'
  });
  await addGroup('use-cases-playback', playbackGroup, {
    title: 'Воспроизведение: скорость и громкость',
    description:
      'Меняем скорость с клавиатуры (персист в конфиге) и громкость ползунком, проверяя реальный вызов set_volume; сам mpv в headless-стенде не проверяется (см. COVERAGE.md).',
  });
  await addGroup('use-cases-url-import', importGroup, {
    title: 'Импорт по ссылке: статья и подтверждение',
    description:
      'Открываем импорт по ссылке, загружаем статью с локального HTTP-сервера, сверяем текст с ответом бэкенда, оставляем предпросмотр открытым и подтверждаем добавление записи с источником url; синтез новой записи без бандла модели штатно завершается ошибкой.'
  });
  await addGroup('use-cases-settings', settingsGroup, {
    title: 'Настройки: поиск, переход и сохранение/сброс',
    description:
      'Ищем поле, переходим по Enter и сбрасываем поиск; затем проверяем сохранение переключателя превью, ширины и масштаба чтения, гейт предпросмотра (созданная запись без бандла модели штатно получает ошибку синтеза), сброс к заводским значениям и персист.'
  });
  await addGroup(REAL_GROUP, realSynthesisGroup, {
    title: 'Реальный синтез: GigaEdge',
    description:
      'Подключаем локальный настоящий бандл GigaEdge в изолированный профиль, переключаем движок и голос, синтезируем короткий текст через предпросмотр, проверяем готовую аудиозапись, снимок генерации, временные метки и диалог «Параметры записи».',
  });
} catch (error) {
  console.error(error);
  process.exitCode = 1;
} finally {
  await services.stop();
  console.log(JSON.stringify({ results }));
  if (results.some((result) => result.result !== 'pass')) process.exitCode = 1;
}

async function runGroup(name, body, meta) {
  const state = await openScenario(name, meta);
  try {
    await dismissFirstRunPrompt(state.cdp);
    await body(state);
    const manifest = await finishScenario(state);
    return { name, result: manifest.result, steps: manifest.steps.length };
  } catch (error) {
    const manifest = await finishScenario(state, error);
    console.error(`${name}: ${manifest.error}`);
    return { name, result: 'fail', steps: manifest.steps.length, error: manifest.error };
  }
}

// ── Groups ──────────────────────────────────────────────────────────────────

async function clipboardGroup(state) {
  await step(
    state,
    'clipboard-add',
    'Кладём текст в E2E-буфер, нажимаем «Добавить» и проверяем, что предпросмотр показывает исходник и нормализованный текст от реального бэкенда.',
    async (cdp) => {
      await waitFor(cdp, "document.querySelector('button') ? true : null", 'app mounted');
      await cdp.evaluate(`window.__E2E_CLIPBOARD_TEXT__ = ${JSON.stringify(CLIP_TEXT)}`);
      await clickByText(cdp, 'Добавить');
      await waitFor(cdp, "document.body.innerText.includes('Предпросмотр нормализации') ? true : null", 'preview dialog');
      await waitFor(cdp, "[...document.querySelectorAll('pre')].length >= 2 && [...document.querySelectorAll('pre')][1].textContent.trim().length > 0 ? true : null", 'normalized pane', { timeoutMs: 30_000 });
      const panes = await cdp.evaluate(`(() => {
        const pre = [...document.querySelectorAll('pre')].map((el) => el.textContent.trim());
        return { panes: pre };
      })()`);
      assert.ok(panes?.panes.length >= 2, 'preview panes are missing');
      assert.ok(panes.panes[0].includes('IPv6'), 'original pane lost the clipboard text');
      const normalized = await invoke('preview_normalize', { text: CLIP_TEXT });
      assert.equal(typeof normalized.normalized, 'string');
      assert.ok(normalized.normalized.length > 0, 'preview returned an empty normalization');
      assert.notEqual(normalized.normalized, CLIP_TEXT, 'normalization did not change IPv6');
      assert.ok(
        !normalized.normalized.includes('IPv6'),
        `IPv6 survived normalization: ${normalized.normalized}`,
      );
      assert.ok(
        normalized.normalized.includes('API'),
        `default native TeraTTS profile should keep Latin text: ${normalized.normalized}`,
      );
      assert.match(normalized.normalized, /шесть/, 'IPv6 reading lost the number');
      assert.ok(
        panes.panes[1].includes(normalized.normalized.trim()),
        'UI preview does not match the backend normalization',
      );
      return { original: panes.panes[0], normalizedFromBackend: normalized.normalized };
    },
  );

  await step(
    state,
    'format-and-edit',
    'Выбираем формат Markdown, переходим в редактор, дописываем к тексту «— проверка» и проверяем, что предпросмотр и бэкенд пересчитали нормализацию.',
    async (cdp) => {
      const selected = await chooseSelect(cdp, 'Формат источника', 'Markdown');
      assert.ok(selected, 'Markdown source format was not selectable');
      await clickByText(cdp, 'Редактировать');
      await waitFor(cdp, "document.querySelector('textarea') ? true : null", 'preview editor');
      const edited = `${CLIP_TEXT} — проверка`;
      await setInput(cdp, 'textarea', edited);
      await waitFor(cdp, `document.querySelector('textarea')?.value.includes('проверка') ? true : null`, 'edited textarea');
      const beforeBackend = await invoke('preview_normalize', { text: CLIP_TEXT });
      const backend = await invoke('preview_normalize', { text: edited });
      assert.notEqual(
        backend.normalized,
        beforeBackend.normalized,
        'editing did not change normalization',
      );
      assert.ok(
        backend.normalized.includes('API'),
        'edited text lost the native Latin reading',
      );
      await waitFor(cdp, `[...document.querySelectorAll('pre')].some((el) => (el.textContent || '').trim().includes(${JSON.stringify(backend.normalized.trim())})) ? true : null`, 'edited preview');
      return { format: 'markdown', edited: true, normalizedFromBackend: backend.normalized };
    },
  );

  await step(
    state,
    'synthesize-entry',
    'Нажимаем «Синтезировать», ждём терминальный статус в бэкенде и перезагружаем страницу: в очереди появляется запись с ошибкой, карточка хранит причину и кнопку «Повторить».',
    async (cdp) => {
      // «Read now» would start a real mpv instance; keep it off and assert
      // that the real synthesis task still starts and terminates.
      await cdp.evaluate(`(() => {
        const toggle = document.querySelector('[role="switch"]');
        if (toggle?.getAttribute('aria-checked') === 'true') toggle.click();
      })()`);
      const before = (await invoke('get_entries')).length;
      await clickByText(cdp, 'Синтезировать');
      await waitUntilBridge('entry added by preview', async () => (await invoke('get_entries')).length > before);
      const entry = await waitUntilBridge(
        'synthesis terminal status',
        async () => {
          const entries = await invoke('get_entries');
          const found = entries.find((item) => item.original_text.includes('IPv6'));
          return found && ['error', 'ready'].includes(found.status) ? found : null;
        },
        30_000,
      );
      assert.equal(entry.source, 'clipboard');
      assert.ok(
        entry.error_message || entry.audio_path,
        'terminal entry has neither an error message nor generated audio',
      );
      const onDisk = JSON.parse(await readFile(path.join(DATA_DIR, 'history.json'), 'utf8'));
      assert.ok(onDisk.entries.some((item) => item.id === entry.id), 'entry missing from history.json');
      await waitFor(cdp, `!document.body.innerText.includes('Предпросмотр нормализации') ? true : null`, 'preview closed');
      await reloadAndWaitForEntry(cdp, entry.id, 'synthesized entry card');
      const card = await cdp.evaluate(`(() => {
        const el = document.querySelector('[data-entry-id="${entry.id}"]');
        if (!el) return null;
        return {
          failure: el.querySelector('[data-synthesis-failure]')?.getAttribute('data-synthesis-failure') ?? null,
          failureText: el.querySelector('[data-failure-text]')?.textContent ?? null,
          retry: el.querySelector('[aria-label="Повторить"]')?.textContent?.trim() ?? null,
        };
      })()`);
      assert.equal(card?.failure, 'error', 'error card is not marked as a synthesis failure');
      assert.ok(card.failureText && card.failureText.length > 0, 'error card lost the failure reason');
      assert.equal(card.retry, 'Повторить');
      return {
        id: entry.id,
        source: entry.source,
        entryStatus: entry.status,
        errorMessage: entry.error_message,
        failure: card.failure,
        failureText: card.failureText,
        retry: card.retry,
        entries: (await invoke('get_entries')).length,
      };
    },
  );

  await step(
    state,
    'paste-shortcut',
    'Отправляем в страницу реальное событие paste с текстом и проверяем, что бэкенд сохранил новую запись; после перезагрузки она видна в очереди.',
    async (cdp) => {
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
      const entry = await waitUntilBridge('paste entry', async () => {
        const entries = await invoke('get_entries');
        if (entries.length <= before) return null;
        return entries.find((item) => item.original_text === PASTE_TEXT) ?? null;
      });
      const terminal = await waitUntilBridge('paste terminal status', async () => {
        const current = await invoke('get_entry', { id: entry.id });
        return current && ['error', 'ready'].includes(current.status) ? current : null;
      }, 30_000);
      assert.equal(entry.source, 'clipboard');
      await reloadAndWaitForEntry(cdp, entry.id, 'pasted entry card');
      return { id: entry.id, source: entry.source, entryStatus: terminal.status };
    },
  );
}

async function dictionaryGroup(state) {
  await step(
    state,
    'preview-before',
    'Открываем предпросмотр «Слово IPv6 нужно перевести» до изменения словаря и проверяем исходное чтение IPv6.',
    async (cdp) => {
      await cdp.evaluate(`window.__E2E_CLIPBOARD_TEXT__ = ${JSON.stringify(DICT_TEXT)}`);
      await clickByText(cdp, 'Добавить');
      await waitFor(cdp, "document.body.innerText.includes('Предпросмотр нормализации') ? true : null", 'preview dialog');
      await waitFor(cdp, "[...document.querySelectorAll('pre')].length >= 2 && [...document.querySelectorAll('pre')][1].textContent.trim().length > 0 ? true : null", 'normalized pane', { timeoutMs: 30_000 });
      const panes = await cdp.evaluate(`[...document.querySelectorAll('pre')].map((el) => el.textContent)`);
      assert.ok(panes[0].includes('IPv6'), 'original pane lost IPv6');
      const preview = await invoke('preview_normalize', { text: DICT_TEXT });
      assert.match(preview.normalized, /ай пи ви шесть/i, 'default IPv6 reading changed unexpectedly');
      assert.ok(
        panes.some((text) => text.includes(preview.normalized.trim())),
        'preview pane does not show the default IPv6 reading',
      );
      return { normalized: preview.normalized };
    },
  );

  await step(
    state,
    'quick-add',
    'Выделяем IPv6 в исходной панели, нажимаем «В словарь» и проверяем автозаполнение поля слова.',
    async (cdp) => {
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
    },
  );

  await step(
    state,
    'dictionary-saved',
    `Заполняем произношение «${DICT_PRONUNCIATION}», сохраняем словарь и проверяем запись в бэкенде, файл user_dictionary.toml и строку в списке.`,
    async (cdp) => {
      const inputs = await cdp.evaluate(`[...document.querySelectorAll('[role="dialog"] input')]
        .map((el) => ({ placeholder: el.placeholder ?? '', value: el.value, autofocus: el.hasAttribute('data-autofocus') }))`);
      const toInput = inputs.find((item) => item.placeholder.includes('айпи'));
      assert.ok(toInput, 'pronunciation field is missing');
      await setInput(cdp, 'input[placeholder*="айпи"]', DICT_PRONUNCIATION);
      await clickByText(cdp, 'Сохранить');
      await waitUntilBridge('dictionary save', async () => {
        const collections = await invoke('get_dictionaries');
        return collections.find((c) => c.scope === 'global')?.entries
          .some((item) => item.from === 'IPv6' && item.to === DICT_PRONUNCIATION) ? collections : null;
      });
      const file = path.join(DATA_DIR, 'user_dictionary.toml');
      assert.ok(existsSync(file), 'real dictionary file was not written');
      const text = await readFile(file, 'utf8');
      assert.match(text, /IPv6\s*=\s*"интернет протокол шесть"/);
      await waitFor(cdp, `(() => {
        const dialog = [...document.querySelectorAll('[role="dialog"]')]
          .find((el) => (el.textContent || '').includes('Словарь произношений'));
        return dialog?.innerText.includes(${JSON.stringify(DICT_PRONUNCIATION)}) ? true : null;
      })()`, 'saved dictionary row');
      return { file: path.relative(ROOT, file), saved: `IPv6 → ${DICT_PRONUNCIATION}` };
    },
  );

  await step(
    state,
    'preview-recomputed',
    'Закрываем словарь и открываем новый предпросмотр: сохранённое произношение заменило IPv6 на «интернет протокол шесть».',
    async (cdp) => {
      await cdp.evaluate(`(() => {
        const dialog = [...document.querySelectorAll('[role="dialog"]')]
          .find((el) => (el.textContent || '').includes('Словарь произношений'));
        dialog?.querySelector('button.mantine-Modal-close')?.click();
      })()`);
      await waitFor(cdp, `![...document.querySelectorAll('[role="dialog"]')].some((el) => (el.textContent || '').includes('Словарь произношений')) ? true : null`, 'dictionary closed', { timeoutMs: 5000 });
      await key(cdp, 'Escape', 'Escape', 27);
      await waitFor(cdp, `!document.body.innerText.includes('Предпросмотр нормализации') ? true : null`, 'preview closed');
      const preview = await invoke('preview_normalize', { text: DICT_TEXT });
      assert.match(preview.normalized, /интернет протокол шесть/i, 'saved dictionary did not change normalization');
      await cdp.evaluate(`window.__E2E_CLIPBOARD_TEXT__ = ${JSON.stringify(DICT_TEXT)}`);
      await clickByText(cdp, 'Добавить');
      await waitFor(cdp, "[...document.querySelectorAll('pre')].length >= 2 ? true : null", 'fresh preview', { timeoutMs: 30_000 });
      await waitFor(cdp, `[...document.querySelectorAll('pre')].some((el) => (el.textContent || '').includes(${JSON.stringify(DICT_PRONUNCIATION)})) ? true : null`, 'recomputed preview text');
      const panes = await cdp.evaluate(`[...document.querySelectorAll('pre')].map((el) => el.textContent)`);
      assert.ok(panes.some((text) => text.includes(DICT_PRONUNCIATION)), 'preview did not show the dictionary replacement');
      return { normalized: preview.normalized };
    },
  );
}

async function queueGroup(state) {
  await step(
    state,
    'search-and-status',
    'Ищем запись по слову «ПОИСК» и проверяем единственный результат, бейдж статуса и длительность.',
    async (cdp) => {
      await waitFor(cdp, `document.querySelector('[data-entry-id="${READY_ID}"]') ? true : null`, 'seeded entry card');
      await setInput(cdp, 'input[placeholder="Поиск по записям"]', 'ПОИСК');
      await waitFor(cdp, `document.querySelector('input[placeholder="Поиск по записям"]')?.value === 'ПОИСК' ? true : null`, 'search query applied', { timeoutMs: 5000 });
      await waitFor(cdp, `document.querySelectorAll('[data-entry-id]').length === 1 ? true : null`, 'filtered queue', { timeoutMs: 5000 });
      const filtered = await cdp.evaluate(`[...document.querySelectorAll('[data-entry-id]')].map((el) => el.textContent.slice(0, 80))`);
      assert.match(filtered[0], /Тестовая запись/);
      const readyCard = await cdp.evaluate(`(() => {
        const card = document.querySelector('[data-entry-id="${READY_ID}"]');
        return card ? {
          text: card.innerText,
          status: card.querySelector('[data-status-badge]')?.getAttribute('data-status-badge') ?? null,
        } : null;
      })()`);
      assert.equal(readyCard?.status, 'ready', 'seeded entry status badge');
      assert.match(readyCard.text, /ГОТОВО/);
      assert.match(readyCard.text, /0:02/);
      return { filtered: filtered.length, status: readyCard.status, duration: '0:02' };
    },
  );

  await step(
    state,
    'search-shortcuts',
    'Нажимаем Ctrl+F, проверяем фокус в поиске, затем Escape очищает фильтр и возвращает полную очередь.',
    async (cdp) => {
      await key(cdp, 'f', 'KeyF', 70, 2); // Ctrl+F
      await waitFor(cdp, `document.activeElement?.placeholder === 'Поиск по записям' ? true : null`, 'Ctrl+F focus');
      await key(cdp, 'Escape', 'Escape', 27);
      await waitFor(cdp, `document.querySelector('input[placeholder="Поиск по записям"]')?.value === '' ? true : null`, 'Esc clears search');
      await waitFor(cdp, `document.querySelectorAll('[data-entry-id]').length > 1 ? true : null`, 'full queue restored');
      return { shortcut: 'Ctrl+F / Esc', cleared: true };
    },
  );

  await step(
    state,
    'select-and-title',
    'Выбираем запись, переименовываем её через поле заголовка; проверяем значение в бэкенде, а после перезагрузки — в карточке и шапке.',
    async (cdp) => {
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
      await reloadAndWaitForEntry(cdp, READY_ID, 'renamed entry card');
      await cdp.evaluate(`document.querySelector('[data-entry-id="${READY_ID}"]').click()`);
      await waitFor(cdp, `document.querySelector('[data-entry-header]')?.textContent.includes('Заголовок из E2E') ? true : null`, 'entry header after reload');
      const card = await cdp.evaluate(`document.querySelector('[data-entry-id="${READY_ID}"]')?.innerText ?? ''`);
      assert.match(card, /Заголовок из E2E/, 'queue card kept the old title');
      const header = await cdp.evaluate(`document.querySelector('[data-entry-header]')?.textContent ?? ''`);
      assert.match(header, /Заголовок из E2E/);
      return { title: 'Заголовок из E2E' };
    },
  );

  await step(
    state,
    'edit-note',
    'Открываем редактор заметки, сохраняем её через Ctrl+Enter и проверяем заметку в бэкенде и шапке.',
    async (cdp) => {
      await cdp.evaluate(`document.querySelector('[aria-label="Редактировать заметку"]')?.click()`);
      await waitFor(cdp, `document.querySelector('textarea[aria-label="Заметка к записи"]') ? true : null`, 'note editor');
      await setInput(cdp, 'textarea[aria-label="Заметка к записи"]', 'Заметка из E2E');
      await key(cdp, 'Enter', 'Enter', 13, 2); // Ctrl+Enter
      await waitUntilBridge('note persisted', async () => {
        const entry = await invoke('get_entry', { id: READY_ID });
        return entry?.note === 'Заметка из E2E' ? entry : null;
      });
      const notedHeader = await cdp.evaluate(`document.querySelector('[data-entry-header]')?.innerText ?? ''`);
      assert.match(notedHeader, /Заметка из E2E/);
      return { note: 'Заметка из E2E' };
    },
  );

  await step(
    state,
    'context-menu',
    'Открываем контекстное меню карточки и проверяем пункт «Параметры записи…»; меню остаётся открытым.',
    async (cdp) => {
      await cdp.evaluate(`(() => {
        const card = document.querySelector('[data-entry-id="${READY_ID}"]');
        const r = card.getBoundingClientRect();
        card.dispatchEvent(new MouseEvent('contextmenu', {
          bubbles: true, cancelable: true,
          clientX: r.x + r.width / 2, clientY: r.y + r.height / 2,
        }));
      })()`);
      await waitFor(cdp, `document.body.innerText.includes('Параметры записи') ? true : null`, 'queue context menu');
      const menuText = await cdp.evaluate(`document.body.innerText`);
      assert.match(menuText, /Параметры записи/);
      return { menu: 'right-click' };
    },
  );

  await step(
    state,
    'generation-params',
    'Переходим в «Параметры записи…» и проверяем, что диалог показывает сохранённый снимок генерации: движок, голос, частоту, модель и аудио, а не прочерки.',
    async (cdp) => {
      await clickByText(cdp, 'Параметры записи…');
      await waitFor(cdp, `document.body.innerText.includes('Параметры записи') && document.querySelectorAll('[role="dialog"]').length > 0 ? true : null`, 'generation params dialog');
      await waitFor(cdp, `![...document.querySelectorAll('[role="menuitem"]')].some((el) => (el.textContent || '').includes('Параметры записи')) ? true : null`, 'context menu closed after opening params');
      const dialog = await cdp.evaluate(`document.querySelector('[role="dialog"]')?.textContent ?? ''`);
      assert.doesNotMatch(dialog, /Параметры не записаны/, 'generation snapshot is missing');
      assert.match(dialog, /Silero \(нативный\)/);
      assert.match(dialog, /Xenia/);
      assert.match(dialog, /24000 Гц/);
      assert.match(dialog, /silero_v5_ru/);
      assert.match(dialog, /WAV/);
      return { paramsOpened: true, engine: 'silero_native', voice: 'xenia' };
    },
  );

  await step(
    state,
    'markdown-rendered',
    'Закрываем параметры, выбираем Markdown-запись и проверяем отрисованный вид с жирным текстом.',
    async (cdp) => {
      await key(cdp, 'Escape', 'Escape', 27);
      await waitFor(cdp, `![...document.querySelectorAll('[role="dialog"]')].some((el) => (el.textContent || '').includes('Параметры записи')) ? true : null`, 'generation params closed');
      await waitFor(cdp, `document.querySelector('[data-entry-id="${MARKDOWN_ID}"]') ? true : null`, 'markdown entry card');
      await cdp.evaluate(`document.querySelector('[data-entry-id="${MARKDOWN_ID}"]').click()`);
      await waitFor(cdp, `document.querySelector('[data-entry-header]')?.textContent.includes('Markdown-запись') ? true : null`, 'markdown viewer');
      const rendered = await cdp.evaluate(`document.querySelector('[data-reading-width]')?.innerHTML ?? ''`);
      assert.match(rendered, /<strong>/, 'markdown entry is not rendered');
      return { entry: MARKDOWN_ID, mode: 'rendered' };
    },
  );

  await step(
    state,
    'markdown-source',
    'Переключаем вид на «Исходный» и проверяем, что видна разметка «**жирный**», а display_mode сохранён как plain.',
    async (cdp) => {
      const plainClicked = await cdp.evaluate(`(() => {
        const input = document.querySelector('input[name="viewer_display_mode"][value="plain"]');
        if (!input) return false;
        input.click();
        return true;
      })()`);
      assert.ok(plainClicked, 'plain format toggle missing');
      await waitFor(cdp, `document.querySelector('[data-reading-width]')?.textContent.includes('**жирный**') ? true : null`, 'source view');
      await waitUntilBridge('plain display mode persisted', async () => {
        const entry = await invoke('get_entry', { id: MARKDOWN_ID });
        return entry?.display_mode === 'plain' ? entry : null;
      });
      return { entry: MARKDOWN_ID, mode: 'plain' };
    },
  );

  await step(
    state,
    'markdown-rendered-restored',
    'Переключаем вид обратно на «Отрисованный» и проверяем, что display_mode снова rendered.',
    async (cdp) => {
      const renderedClicked = await cdp.evaluate(`(() => {
        const input = document.querySelector('input[name="viewer_display_mode"][value="rendered"]');
        if (!input) return false;
        input.click();
        return true;
      })()`);
      assert.ok(renderedClicked, 'rendered format toggle missing');
      await waitFor(cdp, `document.querySelector('[data-reading-width]')?.innerHTML.includes('<strong>') ? true : null`, 'rendered view restored');
      await waitUntilBridge('rendered display mode persisted', async () => {
        const entry = await invoke('get_entry', { id: MARKDOWN_ID });
        return entry?.display_mode === 'rendered' ? entry : null;
      });
      return { entry: MARKDOWN_ID, mode: 'rendered' };
    },
  );
}

async function playbackGroup(state) {
  await step(
    state,
    'speed-and-volume',
    'Увеличиваем скорость с клавиатуры и проверяем персист в конфиге; меняем громкость ползунком и проверяем реальный вызов set_volume и значение в UI.',
    async (cdp) => {
      await waitFor(cdp, `document.querySelector('[data-entry-id="${READY_ID}"]') ? true : null`, 'seeded entry card');
      await cdp.evaluate(`document.querySelector('[data-entry-id="${READY_ID}"]').click()`);
      // Record (without blocking) the real bridge calls made by the player
      // controls so the volume assertion does not depend on fake UI state.
      await cdp.evaluate(`(() => {
        if (window.__E2E_INVOKED__) return;
        const original = window.__TAURI_INTERNALS__.invoke;
        window.__E2E_INVOKED__ = [];
        window.__TAURI_INTERNALS__.invoke = (cmd, args) => {
          window.__E2E_INVOKED__.push({ cmd, args });
          return original.call(window.__TAURI_INTERNALS__, cmd, args);
        };
      })()`);
      const before = (await invoke('get_config')).speech_rate;
      await cdp.evaluate(`document.querySelector('[aria-label="Скорость воспроизведения"]').focus()`);
      await key(cdp, 'ArrowUp', 'ArrowUp', 38);
      await waitUntilBridge('speed persisted', async () => {
        const config = await invoke('get_config');
        return config.speech_rate > before ? config : null;
      });
      // Mantine renders a div[role=slider], not an input[type=range].
      const handleFocused = await cdp.evaluate(`(() => {
        const root = document.querySelector('[class*="volumeSlider"]');
        const handle = root?.querySelector('[role="slider"]') ?? root?.querySelector('input');
        if (!handle) return false;
        handle.focus();
        return true;
      })()`);
      assert.ok(handleFocused, 'volume slider handle is missing');
      await key(cdp, 'ArrowLeft', 'ArrowLeft', 37);
      await key(cdp, 'ArrowLeft', 'ArrowLeft', 37);
      const volumeValue = await cdp.evaluate(`Number((document.querySelector('[class*="volumeSlider"] [role="slider"]')
        ?? document.querySelector('[class*="volumeSlider"] input'))?.getAttribute('aria-valuenow') ?? -1)`);
      assert.ok(volumeValue > 0 && volumeValue < 1, `volume was not changed: ${volumeValue}`);
      const volumeCall = await waitUntil(
        'set_volume bridge call',
        () => cdp.evaluate(`window.__E2E_INVOKED__
          ?.filter((call) => call.cmd === 'set_volume').at(-1) ?? null`),
        { timeoutMs: 5000 },
      );
      assert.ok(
        Math.abs(Number(volumeCall.args?.volume) - volumeValue) < 0.02,
        `UI volume ${volumeValue} does not match set_volume ${JSON.stringify(volumeCall.args)}`,
      );
      const config = await invoke('get_config');
      return {
        speedBefore: before,
        speedAfter: config.speech_rate,
        volumeUi: volumeValue,
        volumeCall: volumeCall.args,
      };
    },
  );

  // Play/pause and seeking are deliberately not asserted here: mpv in the
  // headless Xvfb session accepts the command but the player never reports a
  // playing state, so such a step would either flake or need a fake success.
  // Recorded as a gap in e2e/COVERAGE.md instead.
}

async function importGroup(state) {
  await step(
    state,
    'url-import',
    'Открываем импорт по ссылке, загружаем локальную статью, сверяем текст с бэкендом и предпросмотром; предпросмотр остаётся открыт.',
    async (cdp) => {
      await cdp.evaluate(`document.querySelector('[aria-label="Файл…"]')?.click()`);
      await waitFor(cdp, `document.body.innerText.includes('По ссылке…') ? true : null`, 'import menu');
      await clickByText(cdp, 'По ссылке…');
      await waitFor(cdp, `document.body.innerText.includes('Добавить по ссылке') ? true : null`, 'URL dialog');
      const url = `http://127.0.0.1:${IMPORT_PORT}/article.html`;
      await setInput(cdp, 'input[placeholder="https://example.com/article"]', url);
      await clickByText(cdp, 'Загрузить');
      await waitFor(cdp, `document.body.innerText.includes('Предпросмотр нормализации') ? true : null`, 'import preview', { timeoutMs: 30_000 });
      await waitFor(cdp, `[...document.querySelectorAll('pre')].length >= 2 && [...document.querySelectorAll('pre')][1].textContent.trim().length > 0 ? true : null`, 'normalized URL preview', { timeoutMs: 30_000 });
      const fetched = await invoke('fetch_url_text', { url });
      assert.match(fetched.text, /Статья с локального сервера/);
      const panes = await cdp.evaluate(`[...document.querySelectorAll('pre')].map((el) => el.textContent)`);
      assert.ok(panes.length >= 2 && panes[1].trim().length > 0, 'URL preview panes are missing');
      assert.ok(panes.some((text) => text.includes('Статья с локального сервера')), 'preview lost the fetched article');
      // Keep the preview open: this is the evidence for the URL import flow.
      return { url, fetchedChars: fetched.text.length, previewPanes: panes.length };
    },
  );

  await step(
    state,
    'url-confirm',
    'Нажимаем «Синтезировать» в открытом предпросмотре URL-статьи и проверяем, что бэкенд добавил запись с источником url; после перезагрузки она видна в очереди.',
    async (cdp) => {
      const before = (await invoke('get_entries')).length;
      await waitFor(cdp, `(() => {
        const button = [...document.querySelectorAll('button')].find((el) => (el.textContent || '').trim() === 'Синтезировать');
        return button && !button.disabled ? true : null;
      })()`, 'synthesize enabled');
      await clickByText(cdp, 'Синтезировать');
      await waitUntilBridge('URL entry added', async () => {
        const entries = await invoke('get_entries');
        return entries.length > before ? entries : null;
      }, 30_000);
      const entry = (await invoke('get_entries')).find((item) =>
        item.source === 'url' && item.original_text.includes('Статья с локального сервера'));
      assert.ok(entry, 'URL confirmation did not add the entry');
      await waitFor(cdp, `!document.body.innerText.includes('Предпросмотр нормализации') ? true : null`, 'preview closed after synthesize');
      const terminal = await waitUntilBridge('URL synthesis terminal', async () => {
        const current = await invoke('get_entry', { id: entry.id });
        return current && ['error', 'ready'].includes(current.status) ? current : null;
      }, 30_000);
      await reloadAndWaitForEntry(cdp, entry.id, 'URL entry card');
      return { entryId: entry.id, source: entry.source, status: terminal.status };
    },
  );
}

async function settingsGroup(state) {
  const flow = {};

  await step(
    state,
    'search-and-enter',
    'Открываем настройки, ищем «масштаб», проверяем фильтр секций и переход по Enter.',
    async (cdp) => {
      await cdp.evaluate(`document.querySelector('[aria-label="Открыть настройки"]').click()`);
      await waitFor(cdp, `document.querySelector('[data-settings-search] input') ? true : null`, 'settings search');
      await setInput(cdp, '[data-settings-search] input', 'масштаб');
      await waitFor(cdp, `document.querySelector('[data-settings-field="reading_scale"]') ? true : null`, 'search hit');
      const visibleFields = await cdp.evaluate(`[...document.querySelectorAll('[data-settings-field]')].map((el) => el.getAttribute('data-settings-field'))`);
      assert.ok(visibleFields.includes('reading_scale'));
      assert.ok(!visibleFields.includes('engine'), 'unrelated section survived the search');
      await cdp.evaluate(`document.querySelector('[data-settings-search] input')
        .dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))`);
      await waitFor(cdp, `document.activeElement?.hasAttribute('data-settings-section-title') && document.body.innerText.includes('Чтение текста') ? true : null`, 'Enter focus', { timeoutMs: 5000 });
      return { fields: visibleFields, focused: 'reading' };
    },
  );

  await step(
    state,
    'settings-initial',
    'Очищаем поиск и показываем исходные настройки «Чтения текста»: предпросмотр включён, ширина узкая, масштаб 100 %.',
    async (cdp) => {
      await cdp.evaluate(`document.querySelector('[data-settings-search] input')
        .dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`);
      await waitFor(cdp, `document.querySelector('[data-settings-search] input')?.value === '' ? true : null`, 'search cleared');
      await waitFor(cdp, `document.querySelector('[data-settings-loaded="true"]') ? true : null`, 'settings loaded');
      const config = await invoke('get_config');
      flow.before = {
        previewDialog: config.preview_dialog_enabled,
        readingWidth: config.reading_width,
        readingScale: config.reading_scale,
      };
      assert.equal(flow.before.previewDialog, true, 'fresh config must have the preview dialog enabled');
      assert.equal(flow.before.readingWidth, 'narrow');
      assert.equal(flow.before.readingScale, 100);
      const ui = await cdp.evaluate(`(() => ({
        preview: document.querySelector('[data-settings-field="preview_dialog_enabled"] input[type="checkbox"]')?.checked ?? null,
        width: document.querySelector('[data-settings-field="reading_width"] input:checked')?.value ?? null,
        scale: document.querySelector('[data-settings-field="reading_scale"]')?.textContent ?? '',
      }))()`);
      assert.equal(ui.preview, flow.before.previewDialog);
      assert.equal(ui.width, flow.before.readingWidth);
      assert.match(ui.scale, /100\s*%/);
      await cdp.evaluate(`document.querySelector('[data-settings-field="reading_scale"]')?.scrollIntoView({ block: 'center' })`);
      return { ...flow.before };
    },
  );

  await step(
    state,
    'settings-changed',
    'Сохраняем настройки без изменений, затем выключаем предпросмотр, расширяем чтение и увеличиваем масштаб; в форме видно «Изменено: 3».',
    async (cdp) => {
      await clickByText(cdp, 'Сохранить');
      await waitFor(cdp, `![...document.querySelectorAll('[role="dialog"]')].some((d) => (d.textContent || '').includes('Настройки')) ? true : null`, 'settings closed after no-op save');
      await waitUntilBridge('settings unchanged after save', async () => {
        const config = await invoke('get_config');
        return config.preview_dialog_enabled === flow.before.previewDialog
          && config.reading_width === flow.before.readingWidth
          && config.reading_scale === flow.before.readingScale ? config : null;
      });
      await cdp.evaluate(`document.querySelector('[aria-label="Открыть настройки"]').click()`);
      await waitFor(cdp, `document.querySelector('[data-settings-loaded="true"]') && document.querySelector('[data-settings-field="preview_dialog_enabled"] input[type="checkbox"]') ? true : null`, 'settings reopened');
      const checkbox = await cdp.evaluate(`(() => {
        const el = document.querySelector('[data-settings-field="preview_dialog_enabled"] input[type="checkbox"]');
        if (!el) return null;
        el.click();
        return el.checked;
      })()`);
      assert.notEqual(checkbox, flow.before.previewDialog, 'preview toggle did not change');
      const widthChanged = await cdp.evaluate(`(() => {
        const el = document.querySelector('[data-settings-field="reading_width"] input[value="wide"]');
        if (!el) return false;
        el.click();
        return true;
      })()`);
      assert.ok(widthChanged, 'reading width control missing');
      const scaleChanged = await cdp.evaluate(`(() => {
        const el = document.querySelector('[data-settings-field="reading_scale"] [aria-label="Увеличить масштаб чтения"]');
        if (!el) return false;
        el.click();
        return true;
      })()`);
      assert.ok(scaleChanged, 'reading scale control missing');
      await waitFor(cdp, `document.querySelector('[data-settings-footer]')?.textContent.includes('Изменено: 3') ? true : null`, 'dirty counter');
      const ui = await cdp.evaluate(`(() => ({
        preview: document.querySelector('[data-settings-field="preview_dialog_enabled"] input[type="checkbox"]')?.checked,
        width: document.querySelector('[data-settings-field="reading_width"] input:checked')?.value,
        scale: document.querySelector('[data-settings-field="reading_scale"]')?.textContent ?? '',
      }))()`);
      assert.equal(ui.preview, !flow.before.previewDialog);
      assert.equal(ui.width, 'wide');
      assert.match(ui.scale, /125\s*%/);
      flow.changed = { previewDialog: !flow.before.previewDialog, readingWidth: 'wide', readingScale: 125 };
      await cdp.evaluate(`document.querySelector('[data-settings-field="reading_scale"]')?.scrollIntoView({ block: 'center' })`);
      return { ...flow.changed };
    },
  );

  await step(
    state,
    'settings-gate',
    'Сохраняем изменения и проверяем, что при выключенном предпросмотре «Добавить» сразу создаёт запись; после перезагрузки она видна в очереди.',
    async (cdp) => {
      await clickByText(cdp, 'Сохранить');
      await waitFor(cdp, `![...document.querySelectorAll('[role="dialog"]')].some((d) => (d.textContent || '').includes('Настройки')) ? true : null`, 'settings closed after change save');
      await waitUntilBridge('preview and reading settings persisted', async () => {
        const config = await invoke('get_config');
        return config.preview_dialog_enabled === flow.changed.previewDialog
          && config.reading_width === flow.changed.readingWidth
          && config.reading_scale === flow.changed.readingScale ? config : null;
      });
      const entriesBefore = (await invoke('get_entries')).length;
      await cdp.evaluate(`window.__E2E_CLIPBOARD_TEXT__ = ${JSON.stringify(GATE_TEXT)}`);
      await clickByText(cdp, 'Добавить');
      await waitUntilBridge('direct add without preview', async () => {
        const entries = await invoke('get_entries');
        return entries.length > entriesBefore ? entries : null;
      });
      const previewShown = await cdp.evaluate(`document.body.innerText.includes('Предпросмотр нормализации')`);
      assert.equal(previewShown, false, 'preview dialog appeared while the preview gate was off');
      const entry = (await invoke('get_entries')).find((item) => item.original_text === GATE_TEXT);
      assert.ok(entry, 'direct add did not persist the gate-check entry');
      await waitUntilBridge('gate entry terminal', async () => {
        const current = await invoke('get_entry', { id: entry.id });
        return current && ['error', 'ready'].includes(current.status) ? current : null;
      }, 30_000);
      await reloadAndWaitForEntry(cdp, entry.id, 'gate entry card');
      return { directAdd: true, entryId: entry.id, previewDialog: flow.changed.previewDialog };
    },
  );

  await step(
    state,
    'settings-reset',
    'Открываем настройки, нажимаем «Сбросить» и показываем заводские значения до сохранения: предпросмотр включён, ширина узкая, масштаб 100 %.',
    async (cdp) => {
      await cdp.evaluate(`document.querySelector('[aria-label="Открыть настройки"]').click()`);
      await waitFor(cdp, `document.querySelector('[data-settings-loaded="true"]') ? true : null`, 'settings reopened for reset');
      await cdp.evaluate(`document.querySelector('#settings-nav-reading')?.click()`);
      await waitFor(cdp, `document.querySelector('[data-settings-field="preview_dialog_enabled"] input[type="checkbox"]') ? true : null`, 'reading section opened for reset');
      await clickByText(cdp, 'Сбросить');
      await waitFor(cdp, `document.querySelector('[data-settings-field="preview_dialog_enabled"] input[type="checkbox"]')?.checked === ${flow.before.previewDialog}
        && document.querySelector('[data-settings-field="reading_width"] input[value="${flow.before.readingWidth}"]')?.checked === true
        && document.querySelector('[data-settings-field="reading_scale"]')?.textContent.includes('${flow.before.readingScale} %') ? true : null`, 'reset restored the factory defaults');
      await cdp.evaluate(`document.querySelector('[data-settings-field="reading_scale"]')?.scrollIntoView({ block: 'center' })`);
      return { ...flow.before, reset: true };
    },
  );

  await step(
    state,
    'settings-reset-saved',
    'Сохраняем сброс и проверяем, что бэкенд вернул заводские значения.',
    async (cdp) => {
      await clickByText(cdp, 'Сохранить');
      await waitFor(cdp, `![...document.querySelectorAll('[role="dialog"]')].some((d) => (d.textContent || '').includes('Настройки')) ? true : null`, 'settings closed after reset save');
      await waitUntilBridge('reset persisted', async () => {
        const config = await invoke('get_config');
        return config.preview_dialog_enabled === flow.before.previewDialog
          && config.reading_width === flow.before.readingWidth
          && config.reading_scale === flow.before.readingScale ? config : null;
      });
      return { resetPersisted: true };
    },
  );
}

// Real GigaEdge synthesis through the isolated profile. The installed bundle
// is borrowed by a symlink instead of being faked or downloaded per run, so
// every assertion below covers the actual model, WAV/Opus file and metadata.
async function realSynthesisGroup(state) {
  let entryId = null;

  await step(
    state,
    'gigaedge-engine',
    'Подключаем к изолированному профилю настоящий бандл GigaEdge, переключаем движок и голос «Мужской» и показываем выбранные значения в настройках.',
    async (cdp) => {
      assert.ok(gigaEdgeManifest, 'real GigaEdge bundle was not prepared for this run');
      assert.ok(
        gigaEdgeManifest.voices?.some((voice) => voice.id === REAL_VOICE),
        `GigaEdge bundle does not ship ${REAL_VOICE}`,
      );
      const availability = await invoke('get_available_engines');
      assert.equal(
        availability.gigaedge?.available,
        true,
        `GigaEdge is not available with the real bundle: ${JSON.stringify(availability.gigaedge?.reason)}`,
      );
      await invoke('update_config', {
        patch: { engine: 'gigaedge', gigaedge_voice: REAL_VOICE },
      });
      const config = await waitUntilBridge('GigaEdge engine switch persisted', async () => {
        const current = await invoke('get_config');
        return current.engine === 'gigaedge' && current.gigaedge_voice === REAL_VOICE
          ? current
          : null;
      });
      await cdp.send('Page.reload', { ignoreCache: true });
      await cdp.waitForReady();
      await waitFor(
        cdp,
        'document.title === "RuVox" && document.getElementById("root")?.childElementCount > 0',
        'reloaded shell with GigaEdge',
      );
      await dismissFirstRunPrompt(cdp, { timeoutMs: 2000 });
      await cdp.evaluate(`document.querySelector('[aria-label="Открыть настройки"]')?.click()`);
      await waitFor(
        cdp,
        `document.querySelector('[data-settings-loaded="true"]') && document.querySelector('[data-settings-field="engine"] input:not([type=hidden])') ? true : null`,
        'settings engine section with GigaEdge',
      );
      const ui = await cdp.evaluate(`(() => ({
        engine: document.querySelector('[data-settings-field="engine"] input:not([type=hidden])')?.value,
        voice: document.querySelector('[data-settings-field="voice"] input:not([type=hidden])')?.value,
      }))()`);
      assert.equal(ui?.engine, 'GigaEdge', 'Settings does not show the active GigaEdge engine');
      assert.equal(ui?.voice, 'Мужской', 'Settings does not show the chosen GigaEdge voice');
      return {
        available: availability.gigaedge.available,
        engine: config.engine,
        voice: config.gigaedge_voice,
        ui,
        bundle: 'local GigaEdge bundle',
      };
    },
  );

  await step(
    state,
    'gigaedge-synthesize',
    'Добавляем короткий русский текст через предпросмотр и запускаем настоящий синтез GigaEdge; ждём терминальную запись, проверяем аудиофайл, длительность, временные метки и снимок генерации, затем показываем готовую карточку, шапку с движком и чип метаданных с голосом.',
    async (cdp) => {
      await key(cdp, 'Escape', 'Escape', 27);
      await waitFor(
        cdp,
        `![...document.querySelectorAll('[role="dialog"]')].some((d) => (d.textContent || '').includes('Настройки')) ? true : null`,
        'settings closed before adding text',
      );
      await waitFor(cdp, "document.querySelector('button') ? true : null", 'app mounted');
      await cdp.evaluate(`window.__E2E_CLIPBOARD_TEXT__ = ${JSON.stringify(REAL_TEXT)}`);
      await clickByText(cdp, 'Добавить');
      await waitFor(
        cdp,
        "document.body.innerText.includes('Предпросмотр нормализации') ? true : null",
        'real-synthesis preview dialog',
      );
      await waitFor(
        cdp,
        "[...document.querySelectorAll('pre')].length >= 2 && [...document.querySelectorAll('pre')][1].textContent.trim().length > 0 ? true : null",
        'normalized pane for real synthesis',
        { timeoutMs: 30_000 },
      );
      const previewPanes = await cdp.evaluate(`(() => [...document.querySelectorAll('pre')].map((el) => el.textContent.trim()))()`);
      assert.equal(previewPanes[0], REAL_TEXT, 'preview lost the clipboard text');
      assert.ok(previewPanes[1].length > 0, 'preview produced no normalized text');
      await cdp.evaluate(`(() => {
        const toggle = document.querySelector('[role="switch"]');
        if (toggle?.getAttribute('aria-checked') === 'true') toggle.click();
      })()`);
      const before = (await invoke('get_entries')).length;
      await clickByText(cdp, 'Синтезировать');
      const entry = await waitUntilBridge(
        'real GigaEdge synthesis terminal',
        async () => {
          const entries = await invoke('get_entries');
          if (entries.length <= before) return null;
          const found = entries.find((item) => item.original_text === REAL_TEXT);
          return found && ['ready', 'error'].includes(found.status) ? found : null;
        },
        60_000,
      );
      assert.equal(entry.status, 'ready', `real GigaEdge synthesis failed: ${entry.error_message}`);
      assert.equal(entry.error_message, null);
      assert.equal(entry.source, 'clipboard');
      assert.ok(entry.audio_path, 'ready GigaEdge entry has no audio_path');
      assert.ok(entry.duration_sec > 0.2, `GigaEdge audio is suspiciously short: ${entry.duration_sec}`);
      const audio = await readFile(path.join(DATA_DIR, 'audio', entry.audio_path));
      assert.ok(audio.length > 1024, 'GigaEdge audio file is empty');
      assert.ok(entry.generation, 'real GigaEdge entry has no generation snapshot');
      const expectedCodec = entry.audio_path.endsWith('.opus') ? 'Ogg Opus' : 'WAV';
      assert.equal(entry.generation.audio_codec, expectedCodec);
      assert.equal(entry.generation.audio_bytes, audio.length);
      assert.equal(
        audio.subarray(0, 4).toString('ascii'),
        entry.audio_path.endsWith('.opus') ? 'OggS' : 'RIFF',
      );
      assert.equal(entry.generation.engine, 'gigaedge');
      assert.equal(entry.generation.voice, REAL_VOICE);
      assert.equal(entry.generation.sample_rate, gigaEdgeManifest.sample_rate);
      assert.equal(entry.generation.model?.name, 'GigaEdge TTS');
      assert.equal(entry.generation.model?.model_id, gigaEdgeManifest.model_id);
      assert.equal(
        entry.generation.model?.bundle_version,
        String(gigaEdgeManifest.bundle_version),
      );
      assert.equal(entry.generation.model?.upstream_revision, gigaEdgeManifest.upstream_revision);
      assert.equal(
        entry.generation.normalized_text_sha256,
        createHash('sha256').update(entry.normalized_text).digest('hex'),
      );
      assert.ok(entry.generation.timings?.total_ms > 0, 'GigaEdge generation timings are empty');
      assert.ok(entry.audio_generated_at, 'ready GigaEdge entry has no audio timestamp');
      const timestamps = await invoke('get_timestamps', { id: entry.id });
      assert.ok(
        Array.isArray(timestamps) && timestamps.length > 0,
        'real GigaEdge synthesis produced no word timestamps',
      );
      const onDisk = JSON.parse(await readFile(path.join(DATA_DIR, 'history.json'), 'utf8'));
      assert.ok(
        onDisk.entries.some((item) => item.id === entry.id),
        'real GigaEdge entry missing from history.json',
      );
      await waitFor(
        cdp,
        `!document.body.innerText.includes('Предпросмотр нормализации') ? true : null`,
        'preview closed after synthesis',
      );
      await reloadAndWaitForEntry(cdp, entry.id, 'real GigaEdge entry card');
      await cdp.evaluate(`document.querySelector('[data-entry-id="${entry.id}"]').click()`);
      await waitFor(
        cdp,
        `document.querySelector('[data-entry-header]')?.textContent.includes('GigaEdge') ? true : null`,
        'entry header with GigaEdge',
      );
      await cdp.evaluate(`document.querySelector('[data-header-metadata]')?.click()`);
      await waitFor(
        cdp,
        `document.querySelector('[data-header-metadata-popover]')?.textContent.includes('Мужской') ? true : null`,
        'metadata popover with the voice',
      );
      const header = await cdp.evaluate(`document.querySelector('[data-entry-header]')?.textContent ?? ''`);
      assert.match(header, /GigaEdge/);
      const metadata = await cdp.evaluate(`document.querySelector('[data-header-metadata-popover]')?.textContent ?? ''`);
      assert.match(metadata, /Мужской/);
      await cdp.evaluate(`document.querySelector('[data-header-metadata]')?.click()`);
      entryId = entry.id;
      return {
        id: entry.id,
        status: entry.status,
        audioPath: entry.audio_path,
        audioBytes: audio.length,
        audioCodec: entry.generation.audio_codec,
        durationSec: entry.duration_sec,
        model: entry.generation.model,
        timings: entry.generation.timings,
        timestamps: timestamps.length,
        metadata: 'GigaEdge / Мужской',
      };
    },
  );

  await step(
    state,
    'gigaedge-params',
    'Открываем «Параметры записи…» у готовой записи и проверяем, что снимок содержит настоящий движок, голос, модель и аудиоформат реального синтеза.',
    async (cdp) => {
      assert.ok(entryId, 'real GigaEdge entry id is missing');
      await cdp.evaluate(`(() => {
        const card = document.querySelector('[data-entry-id="${entryId}"]');
        if (!card) throw new Error('real GigaEdge entry card missing');
        const r = card.getBoundingClientRect();
        card.dispatchEvent(new MouseEvent('contextmenu', {
          bubbles: true, cancelable: true,
          clientX: r.x + r.width / 2, clientY: r.y + r.height / 2,
        }));
      })()`);
      await waitFor(
        cdp,
        `document.body.innerText.includes('Параметры записи') ? true : null`,
        'real entry context menu',
      );
      await clickByText(cdp, 'Параметры записи…');
      await waitFor(
        cdp,
        `document.body.innerText.includes('Параметры записи') && document.querySelectorAll('[role="dialog"]').length > 0 ? true : null`,
        'real generation params dialog',
      );
      await waitFor(
        cdp,
        `![...document.querySelectorAll('[role="menuitem"]')].some((el) => (el.textContent || '').includes('Параметры записи')) ? true : null`,
        'context menu closed after opening real params',
      );
      const dialog = await cdp.evaluate(`document.querySelector('[role="dialog"]')?.textContent ?? ''`);
      assert.doesNotMatch(dialog, /Параметры не записаны/, 'real GigaEdge generation snapshot is missing');
      assert.match(dialog, /GigaEdge/);
      assert.match(dialog, /Мужской/);
      assert.ok(
        dialog.includes(`${gigaEdgeManifest.sample_rate} Гц`),
        'real generation dialog lost the sample rate',
      );
      assert.match(dialog, /GigaEdge TTS/);
      assert.match(dialog, /(Ogg Opus|WAV)/);
      return {
        engine: 'gigaedge',
        voice: 'voice_2',
        modelId: gigaEdgeManifest.model_id,
        sampleRate: gigaEdgeManifest.sample_rate,
        paramsOpened: true,
      };
    },
  );
}


// ── Helpers ─────────────────────────────────────────────────────────────────

function gigaEdgeBundleCandidates() {
  const explicit = env('E2E_GIGAEDGE_BUNDLE', '') || env('GIGAEDGE_BUNDLE', '');
  if (explicit) return [explicit];
  const dataHome = process.env.XDG_DATA_HOME || path.join(homedir(), '.local', 'share');
  return [
    path.join(dataHome, 'ruvox', 'voices', 'gigaedge'),
    path.join(homedir(), '.local', 'share', 'ruvox', 'voices', 'gigaedge'),
  ].filter((candidate, index, all) => candidate && all.indexOf(candidate) === index);
}

async function linkGigaEdgeBundle() {
  const candidates = gigaEdgeBundleCandidates();
  const source = candidates.find((dir) => existsSync(path.join(dir, 'manifest.json')));
  assert.ok(
    source,
    `real GigaEdge bundle not found. Install it in RuVox or point E2E_GIGAEDGE_BUNDLE at a bundle directory. Tried: ${candidates.join(', ')}`,
  );
  const voices = path.join(DATA_DIR, 'voices');
  const target = path.join(voices, 'gigaedge');
  await mkdir(voices, { recursive: true });
  try {
    const existing = await lstat(target);
    if (existing.isSymbolicLink()) {
      await unlink(target);
    } else {
      throw new Error(
        `refusing to replace the existing E2E bundle directory ${target}; unset E2E_KEEP_DATA or remove it before the run`,
      );
    }
  } catch (error) {
    if (error?.code !== 'ENOENT') throw error;
  }
  await symlink(source, target, 'dir');
  return source;
}


async function invoke(cmd, args = {}) {
  return bridgeInvoke(BRIDGE_URL, cmd, args);
}


async function addGroup(name, body, meta) {
  if (GROUP_FILTER.length === 0 || GROUP_FILTER.includes(name)) {
    results.push(await runGroup(name, body, meta));
  }
}

async function waitUntilBridge(label, check, timeoutMs = 15_000) {
  return waitUntil(label, check, { timeoutMs, intervalMs: 150 });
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

async function reloadAndWaitForEntry(cdp, entryId, label) {
  // entry_updated/tts_error are not replayed by the test bridge, so the queue
  // list is refreshed by reloading after the backend has persisted the entry.
  await cdp.send('Page.reload', { ignoreCache: true });
  await cdp.waitForReady();
  await waitFor(cdp, 'document.title === "RuVox" && document.getElementById("root")?.childElementCount > 0', 'reloaded shell');
  await dismissFirstRunPrompt(cdp, { timeoutMs: 2000 });
  await waitFor(cdp, `document.querySelector('[data-entry-id="${entryId}"]') ? true : null`, label);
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

function seedGeneration(text, audioBytes) {
  return {
    engine: 'silero_native',
    voice: 'xenia',
    sample_rate: 24000,
    model: {
      name: 'silero_v5_ru',
      sha256: '7f83b1657ff1fc53b92dc18148a1d65dfc2d4b1fa3d677284addd200126d9069',
      bundle_version: '1',
      model_id: 'e2e-fixture',
    },
    app_version: '0.7.0',
    code_block_mode: 'brief',
    image_mode: 'skip',
    normalized_text_sha256: createHash('sha256').update(text).digest('hex'),
    audio_codec: 'WAV',
    audio_bytes: audioBytes,
    timings: { synthesis_ms: 420, saving_ms: 120, total_ms: 540 },
  };
}

async function seedReadyEntry() {
  const audioDir = path.join(DATA_DIR, 'audio');
  await mkdir(audioDir, { recursive: true });
  const wav = wavSilence(2, 24000);
  await writeFile(path.join(audioDir, `${READY_ID}.wav`), wav);
  await writeFile(path.join(audioDir, `${MARKDOWN_ID}.wav`), wav);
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
    generation: seedGeneration('Введение в тест', wav.length),
    error_message: null,
  };
  const markdownEntry = {
    id: MARKDOWN_ID,
    original_text: MARKDOWN_TEXT,
    normalized_text: MARKDOWN_TEXT,
    status: 'ready',
    format: 'markdown',
    display_mode: null,
    html_source: null,
    source: 'file',
    source_path: null,
    asset_mode: null,
    asset_dir: null,
    asset_fallback_count: 0,
    title: 'Markdown-запись',
    note: 'Заметка про формат',
    created_at: '2026-12-14T00:00:03.000000',
    audio_generated_at: '2026-12-14T00:00:05.000000',
    audio_path: `${MARKDOWN_ID}.wav`,
    timestamps_path: null,
    duration_sec: 2.0,
    was_regenerated: false,
    generation_count: 1,
    generation: seedGeneration(MARKDOWN_TEXT, wav.length),
    error_message: null,
  };
  await writeFile(
    path.join(DATA_DIR, 'history.json'),
    `${JSON.stringify({ version: 1, entries: [entry, markdownEntry] }, null, 2)}\n`,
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
