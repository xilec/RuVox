// First-run bundle prompt scenario (issue #454, task-2).
//
// Drives the real frontend in Chrome through CDP. The download command runs
// through the real gated Tauri bridge against the local channel fixture, and
// success is asserted from real backend state plus the files on disk under
// the isolated RUVOX_DATA_DIR.
//
// Bundle download progress and the terminal notification are observed from
// the real backend bundle_download_* events replayed by the harness shim.
// Backend-state and on-disk assertions remain independent of the UI.
//
// Run from the Nix dev shell:
//   node e2e/runner/first-run.mjs
// Optional overrides: E2E_APP_BIN (prebuilt binary with the e2e-bridge
// feature), E2E_CHROME, E2E_XVFB=external, E2E_DATA_DIR, E2E_*_PORT.

import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import path from 'node:path';

import { startChannelServer } from '../fixtures/channel-server.mjs';
import { defaultArtifactsRoot, env, port, ROOT } from './config.mjs';
import { finishScenario, openScenario, step } from './harness.mjs';
import { bridgeInvoke, ensureAppBinary, resetDataDir, Services } from './services.mjs';
import { waitFor, waitUntil } from './wait.mjs';

const NAME = 'first-run';
const VITE_PORT = port('E2E_VITE_PORT', 1431);
const CDP_PORT = port('E2E_CDP_PORT', 9223);
const BRIDGE_PORT = port('E2E_BRIDGE_PORT', 17891);
const CHANNEL_PORT = port('E2E_CHANNEL_PORT', 14321);
const DISPLAY = env('E2E_DISPLAY', ':101');
const SCRATCH = path.join(ROOT, 'tmp', 'e2e', NAME);
const DATA_DIR = path.resolve(env('E2E_DATA_DIR', path.join(SCRATCH, 'data')));
const BUNDLE_DIR = path.join(DATA_DIR, 'voices', 'teratts');
const BRIDGE_URL = `http://127.0.0.1:${BRIDGE_PORT}`;

process.env.E2E_APP_URL ??= `http://127.0.0.1:${VITE_PORT}`;
process.env.E2E_CDP_URL ??= `http://127.0.0.1:${CDP_PORT}`;
process.env.E2E_BRIDGE_URL ??= BRIDGE_URL;
process.env.E2E_ARTIFACTS = env('E2E_ARTIFACTS', path.resolve(defaultArtifactsRoot()));

function sha256(bytes) {
  return createHash('sha256').update(bytes).digest('hex');
}

async function invoke(cmd, args = {}) {
  return bridgeInvoke(BRIDGE_URL, cmd, args);
}

function promptMetricsExpression() {
  return `(() => {
    const dialog = Array.from(document.querySelectorAll('[role=dialog]')).find((d) =>
      (d.textContent || '').includes('Движок по умолчанию — TeraTTSv2'));
    if (!dialog) return null;
    const r = dialog.getBoundingClientRect();
    const box = (el) => {
      const b = el.getBoundingClientRect();
      return {
        text: (el.textContent || '').trim(),
        x: Math.round(b.x), y: Math.round(b.y),
        w: Math.round(b.width), h: Math.round(b.height),
      };
    };
    return {
      title: dialog.querySelector('h2')?.textContent?.trim() ?? '',
      body: (dialog.textContent || '').slice(0, 300),
      rect: { x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) },
      buttons: Array.from(dialog.querySelectorAll('button')).map(box),
      viewport: { w: window.innerWidth, h: window.innerHeight },
    };
  })()`;
}

function overlaps(a, b) {
  const ix = Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x));
  const iy = Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));
  return ix > 2 && iy > 2;
}

async function clickButton(cdp, label) {
  const point = await cdp.evaluate(`(() => {
    const button = Array.from(document.querySelectorAll('[role=dialog] button')).find((el) =>
      (el.textContent || '').includes(${JSON.stringify(label)}));
    if (!button) return null;
    const r = button.getBoundingClientRect();
    return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
  })()`);
  if (!point) return false;
  for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) {
    await cdp.send('Input.dispatchMouseEvent', {
      type,
      x: point.x,
      y: point.y,
      button: type === 'mouseMoved' ? 'none' : 'left',
      clickCount: type === 'mouseMoved' ? 0 : 1,
    });
  }
  return true;
}

const services = new Services({ name: NAME, scratch: SCRATCH });
services.installSignalCleanup();
let fixture = null;
let state = null;

try {
  await resetDataDir(DATA_DIR);
  await services.startXvfb(DISPLAY);
  await services.startVite(VITE_PORT);
  await services.startChrome({
    cdpPort: CDP_PORT,
    profileDir: path.join(SCRATCH, 'chrome-profile'),
  });

  fixture = await startChannelServer(CHANNEL_PORT);
  services.adoptServer(fixture.server);
  const channelBase = `${fixture.base}/channels`;
  const manifest = JSON.parse(fixture.fixtures.manifest.toString());
  assert.equal(manifest.files.length, 1, 'fixture must contain exactly one payload');
  const payload = manifest.files[0];

  const binary = await ensureAppBinary();
  const initialConfig = await services.startApp({
    binary,
    bridgePort: BRIDGE_PORT,
    dataDir: DATA_DIR,
    display: DISPLAY,
    channelBase,
  });
  assert.equal(initialConfig.engine, 'teratts', 'fresh profile must use the default engine');

  state = await openScenario('first-run', {
    title: 'Первый запуск: баннер TeraTTSv2 и установка бандла',
    description:
      'На свежем профиле приложение предлагает скачать TeraTTSv2. Проверяем верстку баннера, реальную загрузку из локального канала, событие успеха, активацию движка и файлы бандла на диске.',
  });

  await waitFor(
    state.cdp,
    `Array.from(document.querySelectorAll('[role=dialog]')).some((d) =>
      (d.textContent || '').includes('Движок по умолчанию — TeraTTSv2'))`,
    'first-run prompt',
    { timeoutMs: 30_000 },
  );

  await step(
    state,
    'prompt-layout',
    'Проверяем баннер первого запуска: заголовок, размер, кнопки «Скачать» и «Выбрать движок», их геометрию и отсутствие пересечений.',
    async (cdp) => {
      const prompt = await cdp.evaluate(promptMetricsExpression());
      assert.ok(prompt, 'prompt dialog is not visible');
      assert.match(prompt.title, /TeraTTSv2/);
      assert.match(prompt.body, /~410 МБ/);
      const download = prompt.buttons.find((b) => b.text.includes('Скачать'));
      const choose = prompt.buttons.find((b) => b.text.includes('Выбрать движок'));
      assert.ok(download && choose, 'both prompt actions must be rendered');
      assert.ok(download.w > 80 && download.h > 24, 'download button is too small');
      assert.ok(prompt.rect.w > 300 && prompt.rect.h > 150, 'prompt box is degenerate');
      assert.ok(
        prompt.rect.x >= 0 && prompt.rect.y >= 0
          && prompt.rect.x + prompt.rect.w <= prompt.viewport.w + 1
          && prompt.rect.y + prompt.rect.h <= prompt.viewport.h + 1,
        'prompt leaves the viewport',
      );
      assert.ok(!overlaps(download, choose), 'prompt buttons overlap');
      return {
        title: prompt.title,
        rect: prompt.rect,
        buttons: prompt.buttons,
      };
    },
  );

  await step(
    state,
    'layout-metrics',
    'Сверяем общие DOM-метрики баннера: контролы измеримы, пересечений нет.',
    async () => {
      const metrics = state.manifest.steps.find((entry) => entry.name === 'prompt-layout')?.metrics;
      assert.ok(metrics && metrics.boxes.length > 0, 'harness layout metrics missing');
      assert.deepEqual(metrics.overlaps, [], 'prompt controls overlap');
      return { controls: metrics.boxes.length, overlaps: metrics.overlaps.length };
    },
  );

  await step(
    state,
    'download-progress',
    'Нажимаем «Скачать (~410 МБ)» и ждём прогресс-бар реального bundle_download_progress с путём файла из манифеста.',
    async (cdp) => {
      const clicked = await clickButton(cdp, 'Скачать (~410 МБ)');
      assert.ok(clicked, 'download button was not found');

      // The progress bar is driven by the backend's real progress event; its
      // file path comes from the manifest the app actually downloaded.
      const progress = await waitFor(
        cdp,
        `(() => {
          const dialog = Array.from(document.querySelectorAll('[role=dialog]')).find((d) =>
            (d.textContent || '').includes('Скачивается: ${payload.path}'));
          const bar = dialog?.querySelector('[role=progressbar]');
          if (!bar) return null;
          return { percent: Number(bar.getAttribute('aria-valuenow')) };
        })()`,
        'download progress UI',
        { timeoutMs: 15_000, intervalMs: 25 },
      );
      assert.ok(progress.percent > 0 && progress.percent <= 100, 'progress bar did not move');
      return { click: 'Скачать (~410 МБ)', progress };
    },
  );

  // The real command was started by the click above; the terminal event and
  // engine activation come from the backend, not from the runner.
  const engines = await waitUntil(
    'real download in backend',
    async () => {
      const actual = await invoke('get_available_engines');
      return actual?.teratts?.available === true ? actual : null;
    },
    { timeoutMs: 180_000, intervalMs: 250 },
  );

  await step(
    state,
    'download-success-ui',
    'Ждём, что баннер закрылся и появилось уведомление о готовности TeraTTSv2; проверяем, что выбор движка сохранился в конфиге.',
    async (cdp) => {
      const success = await waitFor(
        cdp,
        `(() => {
          const dialogOpen = Array.from(document.querySelectorAll('[role=dialog]')).some((d) =>
            (d.textContent || '').includes('Движок по умолчанию — TeraTTSv2'));
          const notification = Array.from(document.querySelectorAll('.mantine-Notification-root'))
            .map((n) => n.textContent || '')
            .find((text) => text.includes('Движок TeraTTSv2 готов'));
          if (dialogOpen || !notification) return null;
          return { notification: notification.slice(0, 160) };
        })()`,
        'success notification',
        { timeoutMs: 15_000 },
      );
      const config = await invoke('get_config');
      assert.equal(config.engine, 'teratts', 'bundle activation did not persist');
      return { success, persistedEngine: config.engine };
    },
  );

  await step(
    state,
    'bundle-on-disk',
    'Проверяем установленный бандл на диске: манифест, payload, install.json и статус installed в бэкенде.',
    async () => {
      const manifestPath = path.join(BUNDLE_DIR, 'manifest.json');
      const payloadPath = path.join(BUNDLE_DIR, payload.path);
      const installPath = path.join(BUNDLE_DIR, 'install.json');
      assert.deepEqual(await readFile(manifestPath), fixture.fixtures.manifest);
      assert.deepEqual(await readFile(payloadPath), fixture.fixtures.payload);
      const install = JSON.parse(await readFile(installPath, 'utf8'));
      assert.equal(install.bundle_version, String(manifest.bundle_version));
      const status = await invoke('get_model_status');
      const row = status.assets.find((asset) => asset.id === 'teratts');
      assert.ok(row?.installed === true, 'backend does not report the installed bundle');
      return {
        data_dir: DATA_DIR,
        files: [manifestPath, payloadPath, installPath].map((file) => path.relative(ROOT, file)),
        sha256: {
          manifest: sha256(fixture.fixtures.manifest),
          payload: sha256(fixture.fixtures.payload),
        },
        installedVersion: row.installed_version,
        availableAfter: engines.teratts,
      };
    },
  );

  const result = await finishScenario(state);
  state = null;
  process.stdout.write(`${JSON.stringify({
    result: result.result,
    steps: result.steps.length,
    artifacts: path.relative(ROOT, path.join(process.env.E2E_ARTIFACTS, 'first-run')),
    data_dir: path.relative(ROOT, DATA_DIR),
  })}\n`);
  if (result.result !== 'pass') process.exitCode = 1;
} catch (error) {
  console.error(error);
  if (state) await finishScenario(state, error);
  process.exitCode = 1;
} finally {
  await services.stop();
}
