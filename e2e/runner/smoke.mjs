// Minimal S1 smoke: proves Chrome drives the real backend through the bridge.
import path from 'node:path';

import { defaultArtifactsRoot, env, OFFLINE_CHANNEL_BASE, port, ROOT } from './config.mjs';
import { finishScenario, openScenario, step } from './harness.mjs';
import { ensureAppBinary, resetDataDir, Services } from './services.mjs';

const NAME = 'smoke';
const VITE_PORT = port('E2E_VITE_PORT', 1430);
const CDP_PORT = port('E2E_CDP_PORT', 9224);
const BRIDGE_PORT = port('E2E_BRIDGE_PORT', 17892);
const DISPLAY = env('E2E_DISPLAY', ':106');
const SCRATCH = path.join(ROOT, 'tmp', 'e2e', NAME);
const DATA_DIR = path.resolve(env('E2E_DATA_DIR', path.join(SCRATCH, 'data')));

process.env.E2E_APP_URL ??= `http://127.0.0.1:${VITE_PORT}`;
process.env.E2E_CDP_URL ??= `http://127.0.0.1:${CDP_PORT}`;
process.env.E2E_BRIDGE_URL ??= `http://127.0.0.1:${BRIDGE_PORT}`;
process.env.E2E_ARTIFACTS = env('E2E_ARTIFACTS', path.resolve(defaultArtifactsRoot()));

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
  state = await openScenario('smoke-bridge', {
    title: 'Smoke: мост до реального бэкенда',
    description:
      'Страница открывается в Chrome, приложение отвечает через реальный E2E-мост и настоящий бэкенд.',
  });

  await step(
    state,
    'app-loaded',
    'Приложение загружено: проверяем заголовок, корневой узел и непустой текст интерфейса.',
    async (cdp) => {
      const shell = await cdp.evaluate(`(() => ({
        title: document.title,
        rootChildren: document.getElementById('root')?.childElementCount ?? 0,
        chars: document.body.innerText.length,
      }))()`);
      // The product name lives in <title>, not in the rendered UI text.
      if (shell.title !== 'RuVox' || shell.rootChildren === 0 || shell.chars === 0) {
        throw new Error('app shell did not render');
      }
      return { title: shell.title, chars: shell.chars };
    },
  );

  await step(
    state,
    'real-get-config',
    'Вызываем get_config через внедрённый Tauri-шим и проверяем, что ответ — настоящая конфигурация бэкенда.',
    async (cdp) => {
      const config = await cdp.evaluate(
        "window.__TAURI_INTERNALS__.invoke('get_config')",
      );
      if (!config || typeof config.engine !== 'string') {
        throw new Error('bridge did not return a real UIConfig');
      }
      return { engine: config.engine };
    },
  );

  await step(
    state,
    'layout-metrics',
    'Проверяем, что на экране нет пересечений DOM-элементов.',
    async () => {
      const metrics = state.manifest.steps.at(-1)?.metrics;
      if (!metrics) throw new Error('layout metrics missing');
      if (metrics.boxes.length === 0) throw new Error('layout metrics found no elements');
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
