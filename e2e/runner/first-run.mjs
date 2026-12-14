// First-run bundle prompt scenario (issue #454, task-2).
//
// Drives the real frontend in Chrome through CDP. The download command runs
// through the real gated Tauri bridge against the local channel fixture, and
// success is asserted from real backend state plus the files on disk under
// the isolated RUVOX_DATA_DIR.
//
// LIMITATION: the S1 bridge does not forward backend Tauri events to the
// browser yet. The event shim below records the frontend's local event
// listeners so this runner can deliver progress and terminal events into the
// UI. Progress payloads are computed from the fixture's real manifest; the
// terminal event is emitted only after `get_available_engines` reports the
// real bundle as installed. Delete this workaround once the bridge forwards
// events, keeping the backend and disk assertions unchanged.
//
// Run from the Nix dev shell:
//   node e2e/runner/first-run.mjs
// Optional overrides: E2E_APP_BIN (prebuilt binary with the e2e-bridge
// feature), E2E_CHROME, E2E_XVFB=external, E2E_DATA_DIR, E2E_*_PORT.

import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, openSync, readdirSync, statSync } from 'node:fs';
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { startChannelServer } from '../fixtures/channel-server.mjs';
import { finishScenario, openScenario, step } from './harness.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const env = (name, fallback) => process.env[name] ?? fallback;
const port = (name, fallback) => Number(env(name, String(fallback)));

const VITE_PORT = port('E2E_VITE_PORT', 1431);
const CDP_PORT = port('E2E_CDP_PORT', 9223);
const BRIDGE_PORT = port('E2E_BRIDGE_PORT', 17891);
const CHANNEL_PORT = port('E2E_CHANNEL_PORT', 14321);
const DISPLAY = env('E2E_DISPLAY', ':101');
const SCRATCH = path.join(ROOT, 'tmp', 'e2e', 'first-run');
const DATA_DIR = path.resolve(env('E2E_DATA_DIR', path.join(SCRATCH, 'data')));
const CHROME_PROFILE = path.join(SCRATCH, 'chrome-profile');
const ARTIFACTS = path.resolve(env('E2E_ARTIFACTS', path.join(ROOT, 'tmp', 'e2e-artifacts')));
const APP_URL = `http://127.0.0.1:${VITE_PORT}`;
const BRIDGE_URL = `http://127.0.0.1:${BRIDGE_PORT}`;
const CDP_URL = `http://127.0.0.1:${CDP_PORT}`;
const BUNDLE_DIR = path.join(DATA_DIR, 'voices', 'teratts');

process.env.E2E_APP_URL = APP_URL;
process.env.E2E_BRIDGE_URL = BRIDGE_URL;
process.env.E2E_CDP_URL = CDP_URL;
process.env.E2E_ARTIFACTS = ARTIFACTS;
process.env.E2E_COMMIT ??= currentCommit();

const children = [];
let fixture = null;
let state = null;

try {
  process.stdout.write(`first-run: preparing ${SCRATCH}\n`);
  await mkdir(path.join(SCRATCH, 'logs'), { recursive: true });
  if (env('E2E_KEEP_DATA', '0') !== '1') {
    await rm(DATA_DIR, { recursive: true, force: true });
  }
  await rm(CHROME_PROFILE, { recursive: true, force: true });

  fixture = await startChannelServer(CHANNEL_PORT);
  const channelBase = `${fixture.base}/channels`;
  const manifest = JSON.parse(fixture.fixtures.manifest.toString());
  assert.equal(manifest.files.length, 1, 'fixture must contain exactly one payload');
  const payload = manifest.files[0];

  if (env('E2E_XVFB', 'auto') !== 'external') {
    // Xvfb must not inherit the dev shell's LD_LIBRARY_PATH: its EGL probe
    // then aborts on the host's NVIDIA driver. A minimal environment keeps
    // the virtual display alive and independent of the desktop session.
    const xvfbEnv = {
      PATH: env('PATH', '/usr/bin:/bin'),
      HOME: env('HOME', '/tmp'),
      XDG_RUNTIME_DIR: env('XDG_RUNTIME_DIR', '/tmp'),
    };
    launch('xvfb', 'Xvfb', [DISPLAY, '-screen', '0', '1920x1080x24', '-nolisten', 'tcp'], {
      env: xvfbEnv,
      envOnly: true,
    });
    await sleep(1000);
  }

  launch('vite', path.join(ROOT, 'node_modules', '.bin', 'vite'), [
    '--port', String(VITE_PORT), '--strictPort', '--host', '127.0.0.1',
  ]);
  await waitUntil('Vite frontend', async () => (await fetch(APP_URL)).ok, 60_000);

  const chrome = findChrome();
  launch('chrome', chrome, [
    '--headless=new',
    '--no-sandbox',
    '--disable-gpu',
    '--disable-dev-shm-usage',
    '--no-first-run',
    '--no-default-browser-check',
    '--window-size=1280,900',
    `--remote-debugging-port=${CDP_PORT}`,
    `--user-data-dir=${CHROME_PROFILE}`,
    'about:blank',
  ]);
  await waitUntil('Chrome CDP', async () => (await fetch(`${CDP_URL}/json/version`)).ok, 60_000);

  const binary = await appBinary();
  launch('app', binary, [], {
    env: {
      RUVOX_DATA_DIR: DATA_DIR,
      RUVOX_E2E_BRIDGE_PORT: String(BRIDGE_PORT),
      RUVOX_MODEL_CHANNEL_BASE: channelBase,
      DISPLAY,
      WAYLAND_DISPLAY: undefined,
    },
  });
  const initialConfig = await waitUntil('real bridge', async () => {
    const config = await invoke('get_config');
    assert.equal(typeof config.engine, 'string');
    return config;
  }, 180_000);
  assert.equal(initialConfig.engine, 'teratts', 'fresh profile must use the default engine');

  state = await openScenario('first-run');
  // Both scripts are registered on the same CDP session and run in order on
  // every new document: the harness shim first, then the event recorder.
  await state.cdp.send('Page.addScriptToEvaluateOnNewDocument', { source: eventShimSource() });
  await state.cdp.send('Page.reload', { ignoreCache: true });
  await state.cdp.waitForReady();

  await cdpWait(
    state.cdp,
    `Array.from(document.querySelectorAll('[role=dialog]')).some((d) =>
      (d.textContent || '').includes('Движок по умолчанию — TeraTTSv2'))`,
    'first-run prompt',
  );

  await step(state, 'prompt-layout', async (cdp) => {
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
  });

  await step(state, 'layout-metrics', async () => {
    const metrics = state.manifest.steps.find((entry) => entry.name === 'prompt-layout')?.metrics;
    assert.ok(metrics && metrics.boxes.length > 0, 'harness layout metrics missing');
    assert.deepEqual(metrics.overlaps, [], 'prompt controls overlap');
    return { controls: metrics.boxes.length, overlaps: metrics.overlaps.length };
  });

  await step(state, 'download-progress', async (cdp) => {
    const clicked = await clickButton(cdp, 'Скачать (~410 МБ)');
    assert.ok(clicked, 'download button was not found');

    // Synthetic progress UI (see header): payloads come from the real fixture
    // manifest, not from a guessed UI state.
    const half = Math.floor(payload.size / 2);
    const emitted = await cdp.evaluate(`(() => {
      const emit = window.__e2eEmit;
      if (typeof emit !== 'function') return 0;
      emit('bundle_download_started', { engine: 'teratts' });
      emit('bundle_download_progress', {
        engine: 'teratts', file: ${JSON.stringify(payload.path)},
        file_idx: 0, total_files: 1,
        downloaded_bytes: ${half}, total_bytes: ${payload.size}, skipped: false,
      });
      return 2;
    })()`);
    assert.equal(emitted, 2, 'event shim is missing from the page');

    const progress = await cdpWait(cdp, `(() => {
      const dialog = Array.from(document.querySelectorAll('[role=dialog]')).find((d) =>
        (d.textContent || '').includes('Скачивается: ${payload.path}'));
      const bar = dialog?.querySelector('[role=progressbar]');
      if (!bar) return null;
      return { percent: Number(bar.getAttribute('aria-valuenow')) };
    })()`, 'download progress UI', 15_000);
    assert.ok(progress.percent > 0 && progress.percent < 100, 'progress bar did not move');
    return { click: 'Скачать (~410 МБ)', syntheticEvents: emitted, progress };
  });

  // The real command was started by the click above. Only real backend state
  // may unlock the terminal UI event.
  const engines = await waitUntil('real download in backend', async () => {
    const actual = await invoke('get_available_engines');
    return actual?.teratts?.available === true ? actual : null;
  }, 180_000);

  await step(state, 'download-success-ui', async (cdp) => {
    const emitted = await cdp.evaluate(
      "window.__e2eEmit('bundle_download_finished', { engine: 'teratts', ok: true })",
    );
    assert.equal(emitted, 1, 'terminal event shim is missing');
    const success = await cdpWait(cdp, `(() => {
      const dialogOpen = Array.from(document.querySelectorAll('[role=dialog]')).some((d) =>
        (d.textContent || '').includes('Движок по умолчанию — TeraTTSv2'));
      const notification = Array.from(document.querySelectorAll('.mantine-Notification-root'))
        .map((n) => n.textContent || '')
        .find((text) => text.includes('Движок TeraTTSv2 готов'));
      if (dialogOpen || !notification) return null;
      return { notification: notification.slice(0, 160) };
    })()`, 'success notification', 15_000);
    const config = await invoke('get_config');
    assert.equal(config.engine, 'teratts', 'bundle activation did not persist');
    return { syntheticEvents: emitted, success, persistedEngine: config.engine };
  });

  await step(state, 'bundle-on-disk', async () => {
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
  });

  const artifactDir = state.dir;
  const result = await finishScenario(state);
  state = null;
  process.stdout.write(`${JSON.stringify({
    result: result.result,
    steps: result.steps.length,
    artifacts: path.relative(ROOT, artifactDir),
    data_dir: path.relative(ROOT, DATA_DIR),
  })}\n`);
  if (result.result !== 'pass') process.exitCode = 1;
} catch (error) {
  console.error(error);
  if (state) {
    const dir = state.dir;
    const manifest = await finishScenario(state);
    manifest.result = 'fail';
    manifest.error = error instanceof Error ? error.message : String(error);
    await writeFile(
      path.join(dir, 'manifest.json'),
      `${JSON.stringify(manifest, null, 2)}\n`,
    );
  }
  process.exitCode = 1;
} finally {
  stopChildren();
  fixture?.server.close();
}

function currentCommit() {
  try {
    return execFileSync('git', ['rev-parse', '--short', 'HEAD'], {
      cwd: ROOT,
      encoding: 'utf8',
    }).trim();
  } catch {
    return 'unknown';
  }
}

function sha256(bytes) {
  return createHash('sha256').update(bytes).digest('hex');
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function waitUntil(label, check, timeoutMs = 60_000, intervalMs = 250) {
  const deadline = Date.now() + timeoutMs;
  let lastError = null;
  while (Date.now() < deadline) {
    try {
      const value = await check();
      if (value) return value;
    } catch (error) {
      lastError = error;
    }
    await sleep(intervalMs);
  }
  throw new Error(`${label} timed out after ${timeoutMs} ms${lastError ? `: ${lastError.message}` : ''}`);
}

async function cdpWait(cdp, expression, label, timeoutMs = 30_000) {
  return waitUntil(label, () => cdp.evaluate(expression), timeoutMs, 200);
}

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

function stopChildren() {
  for (const { child, name } of children.reverse()) {
    if (child.exitCode !== null || child.signalCode !== null) continue;
    try {
      process.kill(-child.pid, 'SIGTERM');
    } catch {
      try {
        child.kill('SIGTERM');
      } catch {
        // The process exited between the check and the signal.
      }
    }
    process.stdout.write(`first-run: stopped ${name}\n`);
  }
}

function findChrome() {
  if (process.env.E2E_CHROME) return process.env.E2E_CHROME;
  for (const name of ['chromium', 'google-chrome', 'chromium-browser']) {
    try {
      const found = execFileSync('which', [name], {
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'ignore'],
      }).trim();
      if (found) return found;
    } catch {
      // Try the next name.
    }
  }
  const store = '/nix/store';
  if (existsSync(store)) {
    const entries = readdirSync(store).filter((name) => /-chromium-\d/.test(name));
    for (const entry of entries) {
      const binary = path.join(store, entry, 'bin', 'chromium');
      if (existsSync(binary) && statSync(binary).isFile()) return binary;
    }
  }
  throw new Error('no Chrome/Chromium found; set E2E_CHROME to its binary');
}

async function appBinary() {
  if (process.env.E2E_APP_BIN) return process.env.E2E_APP_BIN;
  const target = env('CARGO_TARGET_DIR', path.join(ROOT, 'target'));
  const binary = path.join(target, 'debug', 'ruvox-tauri');
  if (existsSync(binary)) return binary;

  process.stdout.write('first-run: building app with the e2e-bridge feature\n');
  const build = launch('build', 'cargo', [
    'build', '--manifest-path', path.join(ROOT, 'src-tauri', 'Cargo.toml'),
    '--features', 'e2e-bridge',
  ]);
  const code = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('cargo build timed out')), 15 * 60_000);
    build.once('exit', (value) => {
      globalThis.clearTimeout(timer);
      resolve(value);
    });
  });
  if (code !== 0 || !existsSync(binary)) {
    throw new Error(`cargo build failed (exit ${code}); see tmp/e2e/first-run/logs/build.log`);
  }
  return binary;
}

function eventShimSource() {
  // Keep Tauri events local (foundation behaviour) but expose a recorder to
  // the runner. Real event forwarding is a separate follow-up task.
  return `(() => {
  const internals = window.__TAURI_INTERNALS__;
  const originalInvoke = internals.invoke;
  const listeners = new Map();
  window.__e2eEmit = (event, payload) => {
    const ids = listeners.get(event) || [];
    for (const id of ids) internals.runCallback(id, { event, payload });
    return ids.length;
  };
  internals.invoke = async (cmd, args = {}) => {
    if (cmd === 'plugin:event|listen') {
      const ids = listeners.get(args.event) || [];
      ids.push(args.handler);
      listeners.set(args.event, ids);
      return args.handler;
    }
    if (cmd === 'plugin:event|unlisten') {
      for (const [event, ids] of listeners) {
        listeners.set(event, ids.filter((id) => id !== args.eventId));
      }
      return null;
    }
    return originalInvoke(cmd, args);
  };
})();`;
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
