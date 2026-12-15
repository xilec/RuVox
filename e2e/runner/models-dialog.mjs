// E2E scenario for the «Модели и голоса» dialog (issue #454, task-4).
//
// Chrome renders the real frontend and drives it through CDP; every command
// behind the dialog goes over the test bridge into the real Tauri backend.
// The model channel is a local fixture, so the install finishes in seconds.
// Progress and the post-install refresh come from the real bundle_download_*
// events replayed by the harness shim; no synthesized event or manual refresh.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile, stat } from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

import { defaultArtifactsRoot, env, port, ROOT } from './config.mjs';
import { startChannelServer } from '../fixtures/channel-server.mjs';
import { finishScenario, openScenario, step } from './harness.mjs';
import { ensureAppBinary, resetDataDir, Services } from './services.mjs';
import { sleep, waitFor } from './wait.mjs';

const NAME = 'models-dialog';
const VITE_PORT = port('E2E_VITE_PORT', 1433);
const CDP_PORT = port('E2E_CDP_PORT', 9225);
const BRIDGE_PORT = port('E2E_BRIDGE_PORT', 17893);
const CHANNEL_PORT = port('E2E_CHANNEL_PORT', 17903);
const DISPLAY = env('E2E_DISPLAY', ':103');
const SCRATCH = path.join(ROOT, 'tmp', 'e2e', NAME);
const DATA_DIR = path.resolve(env('E2E_DATA_DIR', path.join(SCRATCH, 'data')));

const CHANNEL_BASE = env('E2E_CHANNEL_BASE', `http://127.0.0.1:${CHANNEL_PORT}`);
const BRIDGE_BASE = env('E2E_BRIDGE_URL', `http://127.0.0.1:${BRIDGE_PORT}`);
const APP_URL = env('E2E_APP_URL', `http://127.0.0.1:${VITE_PORT}`);
const CDP_BASE = env('E2E_CDP_URL', `http://127.0.0.1:${CDP_PORT}`);

const SETTINGS_TITLE = 'Настройки';
const MODELS_TITLE = 'Модели и голоса';
const PROMPT_TITLE = 'Движок по умолчанию — TeraTTSv2';
const MODEL_LABELS = {
  silero_native: 'Silero (нативный)',
  teratts: 'TeraTTSv2',
  gigaedge: 'GigaEdge',
};

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

/** Visible dialog with the given title, or null. */
function dialogExpression(title) {
  // Match the modal header, not its body: the Settings dialog also mentions
  // «Модели и голоса» in a settings row and must not be mistaken for it.
  return `[...document.querySelectorAll('[role="dialog"]')].find((el) => (el.querySelector('.mantine-Modal-title')?.innerText || '').includes(${JSON.stringify(title)}))`;
}

async function dialogText(cdp, title) {
  return cdp.evaluate(`(() => { const d = ${dialogExpression(title)}; return d ? d.innerText : null; })()`);
}

async function closeDialog(cdp, title) {
  const closed = await cdp.evaluate(`(() => {
    const dialog = ${dialogExpression(title)};
    const button = dialog?.querySelector('.mantine-Modal-close');
    if (!button) return false;
    button.click();
    return true;
  })()`);
  if (!closed) throw new Error(`cannot close dialog ${title}`);
  await waitFor(cdp, `!${dialogExpression(title)}`, `${title} closed`);
}

async function clickSettingsGear(cdp) {
  const selector = '[aria-label="Открыть настройки"]';
  await waitFor(cdp, `Boolean(document.querySelector(${JSON.stringify(selector)}))`, 'settings gear');
  await cdp.evaluate(`document.querySelector(${JSON.stringify(selector)}).click()`);
}

async function clickButton(cdp, label, { dialogTitle, rowText } = {}) {
  const clicked = await cdp.evaluate(`(() => {
    const root = ${dialogTitle ? dialogExpression(dialogTitle) : 'document'};
    if (!root) return null;
    const scope = ${rowText ? `[...root.querySelectorAll('tr')].find((tr) => (tr.innerText || '').includes(${JSON.stringify(rowText)}))` : 'root'};
    if (!scope) return null;
    const button = [...scope.querySelectorAll('button')].find((el) =>
      (el.innerText || '').trim() === ${JSON.stringify(label)});
    if (!button) return null;
    button.scrollIntoView({ block: 'center' });
    button.click();
    return true;
  })()`);
  if (!clicked) throw new Error(`button ${JSON.stringify(label)} not found${rowText ? ` in row ${rowText}` : ''}`);
}

/** Layout of the visible dialog only: background modals legitimately sit
 *  underneath it and are not part of the surface under test. */
async function dialogMetrics(cdp, title) {
  return cdp.evaluate(`(() => {
    const dialog = ${dialogExpression(title)};
    if (!dialog) return null;
    const boxes = [...dialog.querySelectorAll('button, tr, [role="option"]')].map((el) => {
      const r = el.getBoundingClientRect();
      return { el, text: (el.innerText || '').trim().slice(0, 60), x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) };
    });
    const overlaps = [];
    for (let i = 0; i < boxes.length; i++) {
      for (let j = i + 1; j < boxes.length; j++) {
        const a = boxes[i], b = boxes[j];
        if (a.el.contains(b.el) || b.el.contains(a.el)) continue;
        const ix = Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x));
        const iy = Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));
        if (ix > 2 && iy > 2 && a.text && b.text) overlaps.push([a.text, b.text, ix * iy]);
      }
    }
    return { boxes: boxes.map(({ el, ...box }) => box), overlaps: overlaps.slice(0, 10), checked: true };
  })()`);
}

async function backendStatus(cdp, force = false) {
  return cdp.evaluate(`window.__TAURI_INTERNALS__.invoke('get_model_status', { force: ${force} }).then((status) => ({
    channel_error: status.channel_error,
    assets: status.assets.map((a) => ({
      id: a.id, installed: a.installed, active: a.active,
      installed_version: a.installed_version, model_id: a.model_id,
      upstream_revision: a.upstream_revision, bundled_voices: a.bundled_voices,
      installed_bytes: a.installed_bytes, latest_version: a.latest_version,
      latest_bytes: a.latest_bytes, deletable: a.deletable, error: a.error,
    })),
  }))`);
}

const assetById = (status, id) => status.assets.find((a) => a.id === id);

/** Read the served channel and manifest: the assertions below are derived
 *  from the fixture the backend actually downloaded, not hard-coded copies. */
export async function readFixture(channelBase = process.env.E2E_CHANNEL_BASE ?? CHANNEL_BASE) {
  if (!channelBase) throw new Error('E2E_CHANNEL_BASE is required');
  const channelUrl = `${channelBase.replace(/\/$/, '')}/channels/teratts.json`;
  const channel = await fetch(channelUrl, { signal: AbortSignal.timeout(30_000) }).then((response) => {
    if (!response.ok) throw new Error(`channel fixture: HTTP ${response.status}`);
    return response.json();
  });
  const manifestBytes = Buffer.from(
    await fetch(channel.manifest_url, { signal: AbortSignal.timeout(30_000) }).then((response) => response.arrayBuffer()),
  );
  assert.equal(sha256(manifestBytes), channel.manifest_sha256);
  const manifest = JSON.parse(manifestBytes.toString());
  const [file] = manifest.files;
  assert.equal(file.path, 'models/a.bin');
  const assetUrl = new URL(file.asset, channel.manifest_url).toString();
  const payload = Buffer.from(
    await fetch(assetUrl, { signal: AbortSignal.timeout(30_000) }).then((response) => response.arrayBuffer()),
  );
  assert.equal(sha256(payload), file.sha256);
  assert.equal(payload.length, file.size);
  return { channel, manifest, manifestBytes, file, payload, channelUrl };
}

/** Fetch one served channel and the manifest it points at, verifying the
 *  channel's sha256. Engine-specific payload checks stay with the caller. */
export async function readChannelFixture(channelBase, asset) {
  const base = channelBase.replace(/\/$/, '');
  const channelUrl = `${base}/channels/${asset}.json`;
  const channel = await fetch(channelUrl, { signal: AbortSignal.timeout(30_000) }).then((response) => {
    if (!response.ok) throw new Error(`channel fixture ${asset}: HTTP ${response.status}`);
    return response.json();
  });
  const manifestBytes = Buffer.from(
    await fetch(channel.manifest_url, { signal: AbortSignal.timeout(30_000) }).then((response) => response.arrayBuffer()),
  );
  assert.equal(sha256(manifestBytes), channel.manifest_sha256);
  return {
    channel,
    manifest: JSON.parse(manifestBytes.toString()),
    manifestBytes,
    channelUrl,
  };
}

/** Wait for the real bridge before CDP navigation: a Chrome page that mounts
 *  before the backend listens would queue commands against a dead endpoint. */
export async function waitForBridge(base, timeoutMs = 10_000) {
  if (!base) throw new Error('E2E_BRIDGE_URL is required');
  const url = `${base.replace(/\/$/, '')}/invoke`;
  const deadline = Date.now() + timeoutMs;
  for (;;) {
    try {
      const response = await fetch(url, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ cmd: 'get_config', args: {} }),
        signal: AbortSignal.timeout(5_000),
      });
      if (response.ok) return;
    } catch {
      // Not listening yet; retry below.
    }
    if (Date.now() >= deadline) throw new Error(`bridge is not reachable at ${url}`);
    await sleep(100);
  }
}

async function exists(file) {
  try {
    await stat(file);
    return true;
  } catch {
    return false;
  }
}

async function run() {
  // All four endpoints are task-specific; falling back to the harness
  // defaults (1420/9222/17890) would drive another task's services.
  for (const [name, value] of Object.entries({
    E2E_APP_URL: APP_URL,
    E2E_CDP_URL: CDP_BASE,
    E2E_BRIDGE_URL: BRIDGE_BASE,
    E2E_CHANNEL_BASE: CHANNEL_BASE,
    E2E_DATA_DIR: DATA_DIR,
  })) {
    if (!value) throw new Error(`${name} is required for this scenario`);
  }
  for (const [name, value] of Object.entries({
    E2E_APP_URL: APP_URL,
    E2E_CDP_URL: CDP_BASE,
    E2E_BRIDGE_URL: BRIDGE_BASE,
  })) {
    process.env[name] = value;
  }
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
    const channel = await startChannelServer(CHANNEL_PORT);
    services.adoptServer(channel.server);
    process.env.E2E_CHANNEL_BASE = channel.base;
    const fixture = await readFixture(channel.base);
    const binary = await ensureAppBinary();
    await services.startApp({
      binary,
      bridgePort: BRIDGE_PORT,
      dataDir: DATA_DIR,
      display: DISPLAY,
      channelBase: `${channel.base}/channels`,
    });
    state = await openScenario('models-dialog', {
      title: 'Модели и голоса: установка, обновление и удаление из локального канала',
      description:
        'Через реальный бэкенд и локальный фикстурный канал устанавливаем TeraTTSv2 и Silero, проверяем блокировку активной модели, обновляем TeraTTSv2 до новой версии и удаляем её; прогресс, файлы на диске и интерфейс после перезагрузки проверяются.'
    });

    await step(
      state,
      'app-loaded',
      'Открываем приложение: при первом запуске отклоняем баннер через «Выбрать движок», затем открываем «Модели и голоса» из строки настроек.',
      async (cdp) => {
        await waitFor(cdp, 'document.title === "RuVox" && document.getElementById("root")?.childElementCount > 0', 'app shell');
        // A fresh isolated data dir has no bundle: the first-run prompt appears
        // after the availability probe and leads to Settings. Decline it, then
        // open the inventory through the Settings row — the path under test.
        let prompt = false;
        try {
          await waitFor(cdp, `Boolean(${dialogExpression(PROMPT_TITLE)})`, 'first-run prompt', 10_000);
          prompt = true;
          await clickButton(cdp, 'Выбрать движок', { dialogTitle: PROMPT_TITLE });
        } catch {
          await clickSettingsGear(cdp);
        }
        await waitFor(cdp, `Boolean(${dialogExpression(SETTINGS_TITLE)})`, 'Settings dialog');
        if (await cdp.evaluate(`Boolean(${dialogExpression(MODELS_TITLE)})`)) {
          await closeDialog(cdp, MODELS_TITLE);
        }
        await clickButton(cdp, 'Открыть', { dialogTitle: SETTINGS_TITLE });
        await waitFor(cdp, `Boolean(${dialogExpression(MODELS_TITLE)})`, 'models dialog');
        return { first_run_prompt: prompt, opened_from_settings_row: true };
      },
    );

    await step(
      state,
      'models-inventory',
      'Сверяем инвентарь моделей с реальным бэкендом и локальным каналом: строки, версии, кнопки, ошибка канала и отсутствие пересечений контролов.',
      async (cdp) => {
        await waitFor(cdp, `(() => { const d = ${dialogExpression(MODELS_TITLE)}; return d && d.querySelectorAll('tbody tr').length === 3; })()`, 'model rows');
        const text = await dialogText(cdp, MODELS_TITLE);
        assert.ok(text, 'models dialog text');
        const status = await backendStatus(cdp, true);
        const teratts = assetById(status, 'teratts');

        // Backend state against the served channel fixture.
        assert.equal(status.assets.length, 3);
        assert.deepEqual(status.assets.map((a) => a.id).sort(), ['gigaedge', 'silero_native', 'teratts']);
        assert.equal(teratts.installed, false);
        assert.equal(teratts.latest_version, fixture.channel.bundle_version);
        assert.equal(teratts.latest_bytes, fixture.manifestBytes.length);
        assert.equal(teratts.active, true, 'default engine is active before install');
        assert.match(status.channel_error ?? '', /silero_native/);
        assert.match(status.channel_error ?? '', /gigaedge/);

        // DOM rows and actions against the same fixture.
        const rows = await cdp.evaluate(`(() => {
          const dialog = ${dialogExpression(MODELS_TITLE)};
          return [...dialog.querySelectorAll('tbody tr')].map((tr) => ({
            text: tr.innerText,
            buttons: [...tr.querySelectorAll('button')].map((b) => b.innerText.trim()),
          }));
        })()`);
        assert.equal(rows.length, 3);
        for (const id of Object.keys(MODEL_LABELS)) {
          assert.ok(rows.some((row) => row.text.includes(MODEL_LABELS[id])), `row ${id}`);
        }
        const terattsRow = rows.find((row) => row.text.includes(MODEL_LABELS.teratts));
        assert.match(terattsRow.text, /Версия:\s*—/);
        assert.match(terattsRow.text, /Модель:\s*—/);
        assert.ok(terattsRow.text.includes(`Обновление: ${fixture.channel.bundle_version}`));
        assert.ok(terattsRow.text.includes('Список голосов появится после установки.'));
        assert.ok(terattsRow.buttons.includes('Скачать'));
        assert.ok(!terattsRow.buttons.includes('Удалить'));
        assert.ok(text.includes('Канал обновлений недоступен'), 'channel error is shown');
        assert.ok(text.includes('Проверить обновления'));
        const activeIcons = await cdp.evaluate(`document.querySelectorAll('[data-active-icon]').length`);
        assert.equal(activeIcons, 1);
        const accent = await cdp.evaluate(`(() => {
          const dialog = ${dialogExpression(MODELS_TITLE)};
          const card = dialog.querySelector('[data-accent-card]');
          return [...card.querySelectorAll('[role="radio"], label')].map((el) => el.innerText.trim()).filter(Boolean);
        })()`);
        assert.ok(accent.some((label) => label.includes('Не скачивать')));
        assert.ok(accent.some((label) => label.includes('int8')));
        assert.ok(accent.some((label) => label.includes('fp32')));

        const metrics = await dialogMetrics(cdp, MODELS_TITLE);
        assert.ok(metrics && metrics.boxes.length >= 6, 'dialog has measurable controls');
        assert.deepEqual(metrics.overlaps, [], 'no overlapping controls in the dialog');
        return {
          rows: rows.map((row) => row.text.split('\n')[0]),
          latest_version: teratts.latest_version,
          latest_bytes: teratts.latest_bytes,
          buttons: terattsRow.buttons,
          controls: metrics.boxes,
          overlaps: metrics.overlaps.length,
        };
      },
    );

    await step(
      state,
      'install-teratts',
      'Нажимаем «Скачать» у TeraTTSv2, ждём прогресс реального bundle_download_progress, затем проверяем установку через бэкенд и файлы на диске (манифест, payload, install.json).',
      async (cdp) => {
        await clickButton(cdp, 'Скачать', {
          dialogTitle: MODELS_TITLE,
          rowText: MODEL_LABELS.teratts,
        });

        // The progress bar is driven by the backend's real progress event.
        const progress = await waitFor(cdp, `(() => {
          const dialog = ${dialogExpression(MODELS_TITLE)};
          const row = [...(dialog?.querySelectorAll('tbody tr') ?? [])].find((tr) =>
            (tr.innerText || '').includes(${JSON.stringify(MODEL_LABELS.teratts)}));
          const bar = row?.querySelector('[role=progressbar]');
          const percent = Number(bar?.getAttribute('aria-valuenow'));
          return bar && percent > 0
            && (row.innerText || '').includes('Скачивание: ${fixture.file.path}')
            ? { percent } : null;
        })()`, 'real download progress', 20_000);

        await waitFor(
          cdp,
          `window.__TAURI_INTERNALS__.invoke('get_model_status', { force: true }).then((s) => s.assets.some((a) => a.id === 'teratts' && a.installed))`,
          'real backend install',
          30_000,
        );
        const status = await backendStatus(cdp);
        const teratts = assetById(status, 'teratts');
        assert.equal(teratts.installed_version, fixture.channel.bundle_version);
        assert.equal(teratts.model_id, fixture.manifest.model_id);
        assert.deepEqual(teratts.bundled_voices, fixture.manifest.voices.map((v) => v.id));
        assert.ok(teratts.installed_bytes > 0);

        // Files written by the real command into the isolated data dir.
        const bundleDir = path.join(DATA_DIR, 'voices', 'teratts');
        const manifestOnDisk = await readFile(path.join(bundleDir, 'manifest.json'));
        assert.deepEqual(manifestOnDisk, fixture.manifestBytes);
        const payloadOnDisk = await readFile(path.join(bundleDir, fixture.file.path));
        assert.deepEqual(payloadOnDisk, fixture.payload);
        const record = JSON.parse(await readFile(path.join(bundleDir, 'install.json'), 'utf8'));
        assert.equal(record.bundle_version, fixture.channel.bundle_version);
        assert.equal(record.manifest_sha256, fixture.channel.manifest_sha256);
        assert.equal(await exists(path.join(bundleDir, 'staging')), false);
        assert.equal(await exists(path.join(DATA_DIR, 'voices', 'teratts.staging')), false);

        return {
          bundle_dir: bundleDir,
          installed_version: teratts.installed_version,
          installed_bytes: teratts.installed_bytes,
          files: ['manifest.json', fixture.file.path, 'install.json'],
          progress,
        };
      },
    );

    await step(
      state,
      'ui-refresh-after-install',
      'Ждём событие bundle_download_finished и обновление интерфейса до «Обновление: актуально»; проверяем версию, модель и голос.',
      async (cdp) => {
        // The real bundle_download_finished event refreshes the inventory.
        await waitFor(cdp, `(() => { const d = ${dialogExpression(MODELS_TITLE)}; return d && d.innerText.includes('Обновление: актуально'); })()`, 'event-driven refresh');
        const text = await dialogText(cdp, MODELS_TITLE);
        assert.ok(text.includes(`Версия: ${fixture.channel.bundle_version}`));
        assert.ok(text.includes(`Модель: ${fixture.manifest.model_id}`));
        assert.ok(text.includes(`В комплекте: ${fixture.manifest.voices[0].id}`));
        assert.ok(text.includes('Обновление: актуально'));
        const metrics = await dialogMetrics(cdp, MODELS_TITLE);
        assert.deepEqual(metrics.overlaps, []);
        return { refresh: 'bundle_download_finished', overlaps: metrics.overlaps.length };
      },
    );

    await step(
      state,
      'reload-and-open-from-settings',
      'Перезагружаем страницу, открываем модели из настроек и проверяем, что после установки нет «Скачать», «Удалить» показана и заблокирована для активного бандла.',
      async (cdp) => {
        await cdp.send('Page.reload', { ignoreCache: true });
        await cdp.waitForReady();
        await waitFor(cdp, 'document.title === "RuVox" && document.getElementById("root")?.childElementCount > 0', 'reloaded shell');
        await waitFor(cdp, `!${dialogExpression(PROMPT_TITLE)}`, 'first-run prompt gone');
        await clickSettingsGear(cdp);
        await waitFor(cdp, `Boolean(${dialogExpression(SETTINGS_TITLE)})`, 'Settings after reload');
        await clickButton(cdp, 'Открыть', { dialogTitle: SETTINGS_TITLE });
        await waitFor(cdp, `Boolean(${dialogExpression(MODELS_TITLE)})`, 'models dialog after reload');
        await waitFor(cdp, `(() => { const d = ${dialogExpression(MODELS_TITLE)}; return d && d.querySelectorAll('tbody tr').length === 3; })()`, 'model rows after reload');

        const rows = await cdp.evaluate(`(() => {
          const dialog = ${dialogExpression(MODELS_TITLE)};
          return [...dialog.querySelectorAll('tbody tr')].map((tr) => ({ text: tr.innerText, buttons: [...tr.querySelectorAll('button')].map((b) => ({ label: b.innerText.trim(), disabled: b.disabled })) }));
        })()`);
        const terattsRow = rows.find((row) => row.text.includes(MODEL_LABELS.teratts));
        assert.ok(terattsRow.text.includes(`Версия: ${fixture.channel.bundle_version}`));
        assert.ok(terattsRow.text.includes(`Модель: ${fixture.manifest.model_id}`));
        assert.ok(terattsRow.text.includes(`В комплекте: ${fixture.manifest.voices[0].id}`));
        assert.ok(!terattsRow.buttons.some((b) => b.label === 'Скачать'), 'no download action once installed');
        const remove = terattsRow.buttons.find((b) => b.label === 'Удалить');
        assert.ok(remove, 'delete action rendered');
        assert.equal(remove.disabled, true, 'active bundle cannot be deleted');
        const metrics = await dialogMetrics(cdp, MODELS_TITLE);
        assert.ok(metrics.boxes.length >= 6);
        assert.deepEqual(metrics.overlaps, []);
        return { buttons: terattsRow.buttons, overlaps: metrics.overlaps.length };
      },
    );

    await step(
      state,
      'install-second-engine',
      'Включаем канал Silero, обновляем инвентарь, скачиваем Silero через кнопку «Скачать» и проверяем установку в бэкенде и на диске.',
      async (cdp) => {
        channel.enableSilero();
        const silero = await readChannelFixture(channel.base, 'silero_native');
        assert.equal(silero.channel.asset, 'silero_native');
        await clickButton(cdp, 'Проверить обновления', { dialogTitle: MODELS_TITLE });
        await waitFor(cdp, `(() => {
          const d = ${dialogExpression(MODELS_TITLE)};
          const row = [...(d?.querySelectorAll('tbody tr') ?? [])].find((tr) =>
            (tr.innerText || '').includes(${JSON.stringify(MODEL_LABELS.silero_native)}));
          return row && (row.innerText || '').includes('Обновление: ${silero.channel.bundle_version}') ? true : null;
        })()`, 'silero channel in the inventory');
        await clickButton(cdp, 'Скачать', { dialogTitle: MODELS_TITLE, rowText: MODEL_LABELS.silero_native });
        await waitFor(cdp, `window.__TAURI_INTERNALS__.invoke('get_model_status', { force: true }).then((s) => s.assets.some((a) => a.id === 'silero_native' && a.installed))`, 'real silero backend install', 30_000);
        await waitFor(cdp, `(() => {
          const d = ${dialogExpression(MODELS_TITLE)};
          const row = [...(d?.querySelectorAll('tbody tr') ?? [])].find((tr) =>
            (tr.innerText || '').includes(${JSON.stringify(MODEL_LABELS.silero_native)}));
          return row && !(row.innerText || '').includes('Скачивание:')
            && (row.innerText || '').includes('Версия: ${silero.channel.bundle_version}') ? true : null;
        })()`, 'silero UI refreshed after install');
        const status = await backendStatus(cdp);
        const sileroStatus = assetById(status, 'silero_native');
        assert.equal(sileroStatus.installed, true);
        assert.equal(sileroStatus.installed_version, silero.channel.bundle_version);
        assert.equal(sileroStatus.model_id, silero.manifest.model_id);
        assert.equal(sileroStatus.active, false);
        assert.ok(sileroStatus.installed_bytes > 0);

        const bundleDir = path.join(DATA_DIR, 'voices', 'silero-native');
        assert.deepEqual(await readFile(path.join(bundleDir, 'manifest.json')), silero.manifestBytes);
        const [file] = silero.manifest.files;
        assert.deepEqual(await readFile(path.join(bundleDir, file.path)), fixture.payload);
        const record = JSON.parse(await readFile(path.join(bundleDir, 'install.json'), 'utf8'));
        assert.equal(record.bundle_version, silero.channel.bundle_version);
        assert.equal(record.manifest_sha256, silero.channel.manifest_sha256);
        return {
          bundle_dir: bundleDir,
          installed_version: sileroStatus.installed_version,
          installed_bytes: sileroStatus.installed_bytes,
          files: ['manifest.json', file.path, 'install.json'],
        };
      },
    );

    await step(
      state,
      'switch-engine-and-update',
      'Поднимаем версию канала TeraTTS до 2 и проверяем, что активный бандл не предлагает обновление; затем переключаем движок на Silero, получаем кнопку «Обновить» и устанавливаем обновление неактивного бандла.',
      async (cdp) => {
        channel.setTerattsVersion('2');
        const updated = await readChannelFixture(channel.base, 'teratts');
        assert.equal(updated.channel.bundle_version, '2');
        assert.equal(updated.manifest.bundle_version, 2);
        await clickButton(cdp, 'Проверить обновления', { dialogTitle: MODELS_TITLE });
        await waitFor(cdp, `(() => {
          const d = ${dialogExpression(MODELS_TITLE)};
          const row = [...(d?.querySelectorAll('tbody tr') ?? [])].find((tr) =>
            (tr.innerText || '').includes(${JSON.stringify(MODEL_LABELS.teratts)}));
          if (!row) return null;
          const buttons = [...row.querySelectorAll('button')].map((b) => ({
            label: (b.innerText || '').trim(),
            disabled: b.disabled,
          }));
          return (row.innerText || '').includes('Обновление: ${updated.channel.bundle_version}')
            && !buttons.some((b) => b.label === 'Обновить')
            && buttons.some((b) => b.label === 'Отложить')
            && buttons.find((b) => b.label === 'Удалить')?.disabled === true ? true : null;
        })()`, 'active model refuses update and delete');


        const switched = await cdp.evaluate(`window.__TAURI_INTERNALS__.invoke('update_config', { patch: { engine: 'silero_native' } }).then(() => true)`);
        assert.equal(switched, true);
        await waitFor(cdp, `window.__TAURI_INTERNALS__.invoke('get_config').then((c) => c.engine === 'silero_native')`, 'engine switched to silero');
        const activeStatus = await backendStatus(cdp, true);
        assert.equal(assetById(activeStatus, 'silero_native').active, true);
        assert.equal(assetById(activeStatus, 'silero_native').installed, true);
        const inactiveTeratts = assetById(activeStatus, 'teratts');
        assert.equal(inactiveTeratts.active, false);
        assert.equal(inactiveTeratts.deletable, true, 'inactive installed bundle is deletable');

        await clickButton(cdp, 'Проверить обновления', { dialogTitle: MODELS_TITLE });
        await waitFor(cdp, `(() => {
          const d = ${dialogExpression(MODELS_TITLE)};
          const row = [...(d?.querySelectorAll('tbody tr') ?? [])].find((tr) =>
            (tr.innerText || '').includes(${JSON.stringify(MODEL_LABELS.teratts)}));
          return row && [...row.querySelectorAll('button')].some((b) => (b.innerText || '').trim() === 'Обновить' && !b.disabled) ? true : null;
        })()`, 'teratts update action');
        await clickButton(cdp, 'Обновить', { dialogTitle: MODELS_TITLE, rowText: MODEL_LABELS.teratts });
        await waitFor(cdp, `window.__TAURI_INTERNALS__.invoke('get_model_status', { force: true }).then((s) => {
          const asset = s.assets.find((a) => a.id === 'teratts');
          return asset && asset.installed_version === '2';
        })`, 'teratts updated to version 2', 30_000);

        const status = await backendStatus(cdp);
        const teratts = assetById(status, 'teratts');
        assert.equal(teratts.installed_version, '2');
        assert.equal(teratts.active, false);
        const bundleDir = path.join(DATA_DIR, 'voices', 'teratts');
        assert.deepEqual(await readFile(path.join(bundleDir, 'manifest.json')), updated.manifestBytes);
        assert.deepEqual(await readFile(path.join(bundleDir, 'models/a.bin')), fixture.payload);
        const record = JSON.parse(await readFile(path.join(bundleDir, 'install.json'), 'utf8'));
        assert.equal(record.bundle_version, '2');
        assert.equal(record.manifest_sha256, updated.channel.manifest_sha256);
        return { engine: 'silero_native', updated_version: teratts.installed_version };
      },
    );

    await step(
      state,
      'delete-inactive-model',
      'Удаляем неактивный TeraTTS через подтверждение в интерфейсе, проверяем удаление каталога и статус installed=false; удаление активного Silero остаётся заблокированным.',
      async (cdp) => {
        await waitFor(cdp, `(() => {
          const d = ${dialogExpression(MODELS_TITLE)};
          const row = [...(d?.querySelectorAll('tbody tr') ?? [])].find((tr) =>
            (tr.innerText || '').includes(${JSON.stringify(MODEL_LABELS.teratts)}));
          return row && (row.innerText || '').includes('Обновление: актуально')
            && [...row.querySelectorAll('button')].some((b) => (b.innerText || '').trim() === 'Удалить' && !b.disabled) ? true : null;
        })()`, 'updated row and enabled delete');
        const activeDeleteDisabled = await cdp.evaluate(`(() => {
          const d = ${dialogExpression(MODELS_TITLE)};
          const row = [...(d?.querySelectorAll('tbody tr') ?? [])].find((tr) =>
            (tr.innerText || '').includes(${JSON.stringify(MODEL_LABELS.silero_native)}));
          const button = [...(row?.querySelectorAll('button') ?? [])].find((b) => (b.innerText || '').trim() === 'Удалить');
          return button ? button.disabled : null;
        })()`);
        assert.equal(activeDeleteDisabled, true, 'active Silero delete must stay disabled');

        await clickButton(cdp, 'Удалить', { dialogTitle: MODELS_TITLE, rowText: MODEL_LABELS.teratts });
        await waitFor(cdp, `Boolean(${dialogExpression('Удалить модель?')})`, 'delete confirmation');
        const confirmation = await dialogText(cdp, 'Удалить модель?');
        assert.match(confirmation ?? '', /TeraTTSv2/);
        await clickButton(cdp, 'Удалить', { dialogTitle: 'Удалить модель?' });
        await waitFor(cdp, `!${dialogExpression('Удалить модель?')}`, 'delete modal closed');
        await waitFor(cdp, `window.__TAURI_INTERNALS__.invoke('get_model_status', { force: false }).then((s) => s.assets.some((a) => a.id === 'teratts' && !a.installed))`, 'teratts removed from backend', 20_000);
        await waitFor(cdp, `(() => {
          const d = ${dialogExpression(MODELS_TITLE)};
          const row = [...(d?.querySelectorAll('tbody tr') ?? [])].find((tr) =>
            (tr.innerText || '').includes(${JSON.stringify(MODEL_LABELS.teratts)}));
          return row && [...row.querySelectorAll('button')].some((b) => (b.innerText || '').trim() === 'Скачать')
            && ![...row.querySelectorAll('button')].some((b) => (b.innerText || '').trim() === 'Удалить') ? true : null;
        })()`, 'teratts row after deletion');

        const status = await backendStatus(cdp);
        const teratts = assetById(status, 'teratts');
        assert.equal(teratts.installed, false);
        assert.equal(teratts.active, false);
        assert.equal(teratts.deletable, false);
        const bundleDir = path.join(DATA_DIR, 'voices', 'teratts');
        assert.equal(await exists(bundleDir), false, 'bundle directory removed');
        assert.equal(await exists(path.join(bundleDir, 'install.json')), false, 'install record removed');
        return { removed: 'teratts', bundle_dir: bundleDir, active_delete_disabled: activeDeleteDisabled };
      },
    );


    const manifest = await finishScenario(state);
    console.log(JSON.stringify({ result: manifest.result, steps: manifest.steps.map((s) => s.name) }));
    if (manifest.result !== 'pass') process.exitCode = 1;
  } catch (error) {
    if (state) await finishScenario(state, error);
    console.error(error);
    process.exitCode = 1;
  } finally {
    await services.stop();
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  await run();
}
