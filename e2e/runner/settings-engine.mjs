// S3: Settings → «Движок и голос» with unavailable engines from the local channel.
// The real backend answers through the test bridge; no bundle is downloaded.
import path from 'node:path';

import { defaultArtifactsRoot, env, OFFLINE_CHANNEL_BASE, port, ROOT } from './config.mjs';
import { dismissFirstRunPrompt, finishScenario, openScenario, step } from './harness.mjs';
import { ensureAppBinary, resetDataDir, Services } from './services.mjs';
import { waitFor } from './wait.mjs';

const ENGINE_LABELS = {
  silero_native: 'Silero (нативный)',
  silero: 'Silero (Python)',
  teratts: 'TeraTTSv2',
  gigaedge: 'GigaEdge',
};

const ACCENT_PATTERN = /^Акцентуация: (нейросеть|словарь|не удалось проверить|проверяю…)$/;

const NAME = 'settings-engine';
const VITE_PORT = port('E2E_VITE_PORT', 1434);
const CDP_PORT = port('E2E_CDP_PORT', 9227);
const BRIDGE_PORT = port('E2E_BRIDGE_PORT', 17895);
const DISPLAY = env('E2E_DISPLAY', ':105');
const SCRATCH = path.join(ROOT, 'tmp', 'e2e', NAME);
const DATA_DIR = path.resolve(env('E2E_DATA_DIR', path.join(SCRATCH, 'data')));

process.env.E2E_APP_URL ??= `http://127.0.0.1:${VITE_PORT}`;
process.env.E2E_CDP_URL ??= `http://127.0.0.1:${CDP_PORT}`;
process.env.E2E_BRIDGE_URL ??= `http://127.0.0.1:${BRIDGE_PORT}`;
process.env.E2E_ARTIFACTS = env('E2E_ARTIFACTS', path.resolve(defaultArtifactsRoot()));

async function closeEngineDropdown(cdp) {
  await cdp.evaluate(`(() => {
    const input = document.querySelector('[data-settings-field="engine"] input:not([type=hidden])');
    input?.focus();
  })()`);
  await cdp.send('Input.dispatchKeyEvent', {
    type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27,
  });
  await cdp.send('Input.dispatchKeyEvent', {
    type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27,
  });
  await waitFor(
    cdp,
    "(() => { const input = document.querySelector('[data-settings-field=\"engine\"] input:not([type=hidden])'); return input?.getAttribute('data-expanded') !== 'true' ? true : null; })()",
    'engine dropdown closed',
  );
}

const services = new Services({ name: NAME, scratch: SCRATCH });
services.installSignalCleanup();
let state;
try {
  await resetDataDir(DATA_DIR);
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
    channelBase: OFFLINE_CHANNEL_BASE,
  });
  state = await openScenario('settings-engine', {
    title: 'Настройки: движок и голос без скачанных бандлов',
    description:
      'Проверяем секцию «Движок и голос»: недоступные движки видны, но не предлагают встроенную загрузку; статус акцента и переход к моделям работают.',
  });

  await step(
    state,
    'app-loaded',
    'Ждём кнопку настроек и вызываем get_config через мост, чтобы убедиться в ответе реального бэкенда.',
    async (cdp) => {
      await waitFor(
        cdp,
        "document.querySelector('[aria-label=\"Открыть настройки\"]') ? true : null",
        'settings entry point',
      );
      const config = await cdp.evaluate(
        "window.__TAURI_INTERNALS__.invoke('get_config')",
      );
      if (!config || typeof config.engine !== 'string') {
        throw new Error('bridge did not return a real UIConfig');
      }
      return { engine: config.engine };
    },
  );

  // A fresh data root raises the first-run bundle prompt; dismiss it so its
  // download button cannot be mistaken for an inline Settings control.
  await step(
    state,
    'prompt-dismissed',
    'Свежий профиль показывает выбор движка при первом запуске; закрываем его, чтобы баннер не пересекался с настройками.',
    async (cdp) => {
      const dismissed = await dismissFirstRunPrompt(cdp, { timeoutMs: 8000 });
      return { dismissed, prompt: dismissed };
    },
  );

  await step(
    state,
    'settings-open',
    'Нажимаем шестерёнку и ждём диалог настроек с секцией «Движок и голос».',
    async (cdp) => {
      await cdp.evaluate(`(() => {
        const button = document.querySelector('[aria-label="Открыть настройки"]');
        if (!button) throw new Error('settings entry point missing');
        button.click();
      })()`);
      await waitFor(
        cdp,
        "document.querySelector('[data-settings-field=\"models\"]') && document.body.innerText.includes('Движок и голос') ? true : null",
        'settings engine section',
      );
      return { section: 'Движок и голос' };
    },
  );

  await step(
    state,
    'engine-options',
    'Открываем список движков, сверяем четыре подписи и что недоступные движки заблокированы в соответствии с get_available_engines.',
    async (cdp) => {
      const availability = await cdp.evaluate(
        "window.__TAURI_INTERNALS__.invoke('get_available_engines')",
      );
      const disabled = Object.entries(availability)
        .filter(([, state]) => !state.available)
        .map(([engine]) => ENGINE_LABELS[engine]);
      if (disabled.length === 0) {
        throw new Error('fixture left every engine available');
      }

      await cdp.evaluate(`(() => {
        const input = document.querySelector('[data-settings-field="engine"] input:not([type=hidden])');
        if (!input) throw new Error('engine selector missing');
        input.click();
      })()`);
      await waitFor(
        cdp,
        "(() => { const input = document.querySelector('[data-settings-field=\"engine\"] input:not([type=hidden])'); const list = document.getElementById(input?.getAttribute('aria-controls') || ''); return list && list.querySelectorAll('[role=\"option\"]').length === 4 ? true : null; })()",
        'engine options',
      );
      const options = await cdp.evaluate(`(() => {
        const input = document.querySelector('[data-settings-field="engine"] input:not([type=hidden])');
        const list = document.getElementById(input.getAttribute('aria-controls'));
        return [...list.querySelectorAll('[role="option"]')].map((el) => ({
          label: el.textContent.trim(),
          disabled: el.getAttribute('data-combobox-disabled') === 'true'
            || el.getAttribute('aria-disabled') === 'true',
        }));
      })()`);
      for (const label of Object.values(ENGINE_LABELS)) {
        const option = options.find((item) => item.label === label);
        if (!option) throw new Error(`engine option missing: ${label}`);
        const expected = disabled.includes(label);
        if (option.disabled !== expected) {
          throw new Error(`${label}: disabled=${option.disabled}, expected ${expected}`);
        }
      }
      await closeEngineDropdown(cdp);

      return { disabled, options: options.length, available: Object.keys(availability).length - disabled.length };
    },
  );

  await step(
    state,
    'no-inline-downloads',
    'Ищем в секции встроенные кнопки «Скачать» и прогресс-бары бандлов — их быть не должно.',
    async (cdp) => {
      const found = await cdp.evaluate(`(() => {
        const dialog = [...document.querySelectorAll('[role="dialog"]')]
          .find((d) => d.textContent.includes('Движок и голос'));
        if (!dialog) throw new Error('settings dialog missing');
        const captions = [
          'Бандл моделей GigaEdge не скачан',
          'Бандл моделей TeraTTS не скачан',
        ];
        return {
          controls: dialog.querySelectorAll('[data-bundle-download], [data-bundle-progress]').length,
          captions: captions.filter((text) => dialog.textContent.includes(text)),
          buttons: [...dialog.querySelectorAll('button')]
            .map((b) => b.textContent.trim())
            .filter((text) => text.startsWith('Скачать')),
        };
      })()`);
      if (found.controls || found.captions.length || found.buttons.length) {
        throw new Error(`inline download UI: ${JSON.stringify(found)}`);
      }
      return found;
    },
  );

  await step(
    state,
    'models-entry',
    'Проверяем строку «Модели»: ровно одна кнопка «Открыть», и она активна.',
    async (cdp) => {
      const models = await cdp.evaluate(`(() => {
        const row = document.querySelector('[data-settings-field="models"]');
        if (!row) throw new Error('models row missing');
        const buttons = [...row.querySelectorAll('button')]
          .filter((b) => b.textContent.trim() === 'Открыть');
        return { count: buttons.length, enabled: buttons[0]?.disabled === false };
      })()`);
      if (models.count !== 1 || !models.enabled) {
        throw new Error(`models entry point unavailable: ${JSON.stringify(models)}`);
      }
      return models;
    },
  );

  await step(
    state,
    'accent-status',
    'Сверяем строку акцента: статус из допустимого набора и ровно одна строка вёрстки.',
    async (cdp) => {
      const accent = await cdp.evaluate(`(() => {
        const row = document.querySelector('[data-settings-field="accent"]');
        if (!row) throw new Error('accent row missing');
        const text = (row.textContent || '').replace(/\\s+/g, ' ').trim();
        const span = row.querySelector('[data-accent-mode]');
        const lineHeight = parseFloat(getComputedStyle(span).lineHeight) || 20;
        const box = row.getBoundingClientRect();
        return { text, lines: Math.round(box.height / lineHeight), height: Math.round(box.height) };
      })()`);
      if (!ACCENT_PATTERN.test(accent.text) || accent.lines !== 1) {
        throw new Error(`accent status is not one line: ${JSON.stringify(accent)}`);
      }
      return accent;
    },
  );

  await step(
    state,
    'layout-metrics',
    'Проверяем DOM-метрики открытого диалога: элементы есть, пересечений нет.',
    async () => {
      const metrics = state.manifest.steps.at(-1)?.metrics;
      if (!metrics) throw new Error('layout metrics missing');
      if (metrics.overlaps.length) {
        throw new Error(`DOM overlaps: ${JSON.stringify(metrics.overlaps)}`);
      }
      return { boxes: metrics.boxes.length, overlaps: 0 };
    },
  );

  const manifest = await finishScenario(state);
  console.log(JSON.stringify({ result: manifest.result, steps: manifest.steps.length }));
  if (manifest.result !== 'pass') process.exitCode = 1;
} catch (error) {
  if (state) await finishScenario(state, error);
  console.error(error);
  process.exitCode = 1;
} finally {
  await services.stop();
}
