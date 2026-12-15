import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import vm from 'node:vm';
import { bridgeShimSource, finishScenario, openScenario, step } from './harness.mjs';
import { Cdp } from './cdp.mjs';
import { assertMirrored, buildLongText } from './preview-scroll.mjs';
import { assertArtifactsRoot, assertDataDir, env, ROOT, TMP_ROOT } from './config.mjs';
import { startChannelServer } from '../fixtures/channel-server.mjs';

// Drives the shim's poll loop with a fake timer so cursor handling is
// deterministic: each tick runs the one timer the shim currently has.
function shimHarness(responses = []) {
  const calls = [];
  const timers = new Map();
  const pageEvents = new Map();
  const storage = new Map();
  let nextTimer = 1;
  let nextResponse = 0;
  const sandbox = {
    window: { addEventListener: (type, fn) => pageEvents.set(type, fn) },
    navigator: {},
    AbortSignal,
    sessionStorage: {
      getItem: (key) => storage.get(key) ?? null,
      setItem: (key, value) => storage.set(key, String(value)),
    },
    fetch: async (url, init) => {
      calls.push({ url, init });
      if (url.endsWith('/events')) {
        const response = responses[nextResponse++] ?? { events: [], next_cursor: 0 };
        if (response instanceof Error) throw response;
        return { ok: true, json: async () => response };
      }
      return { ok: true, json: async () => ({ engine: 'teratts' }) };
    },
    setTimeout: (fn, ms) => {
      const id = nextTimer++;
      timers.set(id, { fn, ms });
      return id;
    },
    clearTimeout: (id) => timers.delete(id),
  };
  const load = () => {
    // A new document drops the previous shim's pending timers and listeners.
    timers.clear();
    pageEvents.clear();
    vm.runInNewContext(bridgeShimSource('http://127.0.0.1:17890'), sandbox);
  };
  load();
  const tick = async () => {
    const next = timers.entries().next().value;
    if (!next) return false;
    timers.delete(next[0]);
    await next[1].fn();
    return true;
  };
  return {
    sandbox,
    internals: () => sandbox.window.__TAURI_INTERNALS__,
    calls,
    tick,
    timers,
    pageEvents,
    storage,
    load,
  };
}

test('channel fixture serves a verified manifest and payload', async () => {
  const { server, base, fixtures } = await startChannelServer();
  try {
    const channel = await fetch(`${base}/channels/teratts.json`).then((r) => r.json());
    assert.equal(channel.asset, 'teratts');
    assert.equal(channel.manifest_url, `${base}/bundles/teratts/manifest.json`);

    const manifest = Buffer.from(
      await fetch(channel.manifest_url).then((r) => r.arrayBuffer()),
    );
    assert.deepEqual(manifest, fixtures.manifest);

    const payload = Buffer.from(
      await fetch(`${base}/bundles/teratts/models__a.bin`).then((r) => r.arrayBuffer()),
    );
    assert.deepEqual(payload, fixtures.payload);
  } finally {
    server.close();
  }
});

test('channel fixture can enable Silero and publish a newer TeraTTS', async () => {
  const { server, base, fixtures, enableSilero, setTerattsVersion } = await startChannelServer();
  try {
    assert.equal((await fetch(`${base}/channels/silero_native.json`)).status, 404);

    enableSilero();
    const silero = await fetch(`${base}/channels/silero_native.json`).then((r) => r.json());
    assert.equal(silero.asset, 'silero_native');
    const sileroManifest = Buffer.from(
      await fetch(silero.manifest_url).then((r) => r.arrayBuffer()),
    );
    assert.deepEqual(sileroManifest, fixtures.sileroManifest);
    assert.equal(JSON.parse(sileroManifest.toString()).model_id, 'e2e-silero');
    const sileroPayload = Buffer.from(
      await fetch(`${base}/bundles/silero_native/models/a.bin`).then((r) => r.arrayBuffer()),
    );
    assert.deepEqual(sileroPayload, fixtures.payload);

    setTerattsVersion('2');
    const channel = await fetch(`${base}/channels/teratts.json`).then((r) => r.json());
    assert.equal(channel.bundle_version, '2');
    const manifest = Buffer.from(
      await fetch(channel.manifest_url).then((r) => r.arrayBuffer()),
    );
    assert.equal(JSON.parse(manifest.toString()).bundle_version, 2);
    assert.notDeepEqual(manifest, fixtures.manifest);
  } finally {
    server.close();
  }
});

test('gallery renders scenario artifacts', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'ruvox-gallery-'));
  const scenario = path.join(root, 'smoke');
  await (await import('node:fs/promises')).mkdir(scenario, { recursive: true });
  await writeFile(
    path.join(scenario, 'manifest.json'),
    JSON.stringify({
      scenario: 'smoke',
      title: 'Smoke-сценарий',
      description: 'Проверяет загрузку приложения.',
      result: 'pass',
      commit: 'abc',
      started_at: '2026-01-01T00:00:00Z',
      browser: 'chrome-cdp',
      steps: [
        {
          name: 'load',
          description: 'Открываем приложение и ждём отрисовку.',
          result: 'ok',
          screenshot: '01-load.png',
          sha256: createHash('sha256').update('png').digest('hex'),
          detail: { chars: 5 },
        },
      ],
    }),
  );
  await writeFile(path.join(scenario, '01-load.png'), Buffer.from('png'));

  const { renderGallery } = await import('./gallery.mjs');
  const result = await renderGallery({ root });
  assert.equal(result.scenarios, 1);
  const html = await readFile(path.join(root, 'index.html'), 'utf8');
  assert.match(html, /Smoke-сценарий/);
  assert.match(html, /Проверяет загрузку приложения\./);
  assert.match(html, /Открываем приложение и ждём отрисовку\./);
  assert.match(html, /01-load\.png/);
  const markdown = await readFile(path.join(root, 'llm.md'), 'utf8');
  assert.match(markdown, /Smoke-сценарий/);
  assert.match(markdown, /Открываем приложение и ждём отрисовку\./);
  assert.match(markdown, /smoke\/01-load\.png/);

  await writeFile(path.join(scenario, '01-load.png'), Buffer.from('tampered'));
  await assert.rejects(renderGallery({ root }), /sha256 mismatch/);
});

test('gallery rejects a manifest without captions', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'ruvox-gallery-meta-'));
  const scenario = path.join(root, 'smoke');
  await (await import('node:fs/promises')).mkdir(scenario, { recursive: true });
  const png = Buffer.from('png');
  await writeFile(path.join(scenario, '01-load.png'), png);
  await writeFile(path.join(scenario, 'manifest.json'), JSON.stringify({
    scenario: 'smoke',
    result: 'pass',
    steps: [{
      name: 'load',
      result: 'ok',
      screenshot: '01-load.png',
      sha256: createHash('sha256').update(png).digest('hex'),
    }],
  }));
  const { renderGallery } = await import('./gallery.mjs');
  await assert.rejects(renderGallery({ root }), /manifest\.title is missing/);
});


test('bridge shim routes app invokes and keeps Tauri events local', async () => {
  const calls = [];
  const sandbox = {
    window: {},
    navigator: {},
    AbortSignal,
    fetch: async (url, init) => {
      calls.push({ url, init });
      return { ok: true, json: async () => ({ engine: 'teratts' }) };
    },
    setTimeout: () => 0,
    clearTimeout: () => {},
  };
  vm.runInNewContext(bridgeShimSource('http://127.0.0.1:17890'), sandbox);

  const internals = sandbox.window.__TAURI_INTERNALS__;
  const handlerId = internals.transformCallback(() => {});
  const listened = await internals.invoke('plugin:event|listen', {
    event: 'x',
    handler: handlerId,
  });
  assert.equal(listened, handlerId);
  assert.equal(calls.length, 0);

  sandbox.window.__TAURI_EVENT_PLUGIN_INTERNALS__.unregisterListener('x', handlerId);
  assert.equal(internals.callbacks.has(handlerId), false);

  const config = await internals.invoke('get_config');
  assert.equal(config.engine, 'teratts');
  assert.equal(calls[0].url, 'http://127.0.0.1:17890/invoke');
  assert.deepEqual(JSON.parse(calls[0].init.body), { cmd: 'get_config', args: {} });
});
test('preview-scroll fixture produces a long, technical source', () => {
  const text = buildLongText(8);
  assert.equal(text.split('\n').length, 8);
  assert.match(text, /getUserData\(\)/);
  assert.match(text, /https:\/\/example\.org/);
  assert.ok(text.length > 1000);
});


test('bridge shim polls events into the matching local listeners', async () => {
  const h = shimHarness([{
    events: [
      { seq: 1, name: 'bundle_download_started', payload: { engine: 'teratts' } },
      {
        seq: 2,
        name: 'bundle_download_progress',
        payload: { engine: 'teratts', file: 'models/a.bin', downloaded_bytes: 8, total_bytes: 16 },
      },
    ],
    next_cursor: 2,
  }]);
  const internals = h.internals();
  const seen = [];
  const started = internals.transformCallback((event) => seen.push(['started', event]));
  const progress = internals.transformCallback((event) => seen.push(['progress', event]));
  await internals.invoke('plugin:event|listen', { event: 'bundle_download_started', handler: started });
  await internals.invoke('plugin:event|listen', { event: 'bundle_download_progress', handler: progress });
  assert.equal(h.calls.length, 0, 'listen must not call the bridge');

  assert.equal(await h.tick(), true);
  assert.ok(h.calls[0].url.endsWith('/events'));
  assert.deepEqual(JSON.parse(h.calls[0].init.body), { cursor: 0 });
  assert.equal(seen.length, 0, 'events wait for their dispatch tick');
  await h.tick();
  await h.tick();
  assert.deepEqual(seen.map((entry) => entry[0]), ['started', 'progress']);
  assert.deepEqual(JSON.parse(JSON.stringify(seen[0][1])), {
    id: 1,
    event: 'bundle_download_started',
    payload: { engine: 'teratts' },
  });
  assert.equal(seen[1][1].payload.file, 'models/a.bin');

  await h.tick();
  assert.deepEqual(JSON.parse(h.calls[1].init.body), { cursor: 2 });
});

test('bridge shim pages large responses without replaying delivered events', async () => {
  const h = shimHarness([
    {
      events: [
        { seq: 1, name: 'bundle_download_progress', payload: { step: 1 } },
        { seq: 2, name: 'bundle_download_progress', payload: { step: 2 } },
      ],
      next_cursor: 2,
    },
    { events: [{ seq: 3, name: 'bundle_download_progress', payload: { step: 3 } }], next_cursor: 3 },
  ]);
  const internals = h.internals();
  const seen = [];
  const id = internals.transformCallback((event) => seen.push(event.payload.step));
  await internals.invoke('plugin:event|listen', { event: 'bundle_download_progress', handler: id });

  for (let i = 0; i < 6; i++) await h.tick();
  assert.deepEqual(seen, [1, 2, 3]);
  assert.deepEqual(h.calls.map((call) => JSON.parse(call.init.body).cursor), [0, 2, 3]);
});

test('bridge shim ignores failed and stale polls but keeps delivered progress', async () => {
  const h = shimHarness([
    { events: [{ seq: 7, name: 'bundle_download_finished', payload: { ok: true } }], next_cursor: 7 },
    new Error('bridge not listening'),
    { events: [{ seq: 5, name: 'bundle_download_finished', payload: { ok: true } }], next_cursor: 4 },
  ]);
  const internals = h.internals();
  const seen = [];
  const id = internals.transformCallback(() => seen.push('finished'));
  await internals.invoke('plugin:event|listen', { event: 'bundle_download_finished', handler: id });

  for (let i = 0; i < 5; i++) await h.tick();
  assert.deepEqual(seen, ['finished'], 'the stale reply must not redeliver events');
  assert.equal([...h.storage.values()][0], '7');
  assert.deepEqual(
    h.calls.map((call) => JSON.parse(call.init.body).cursor),
    [0, 7, 7, 7],
  );
});

test('bridge shim resumes the cursor after a page reload without replaying events', async () => {
  const h = shimHarness([{
    events: [{ seq: 1, name: 'bundle_download_finished', payload: { ok: true } }],
    next_cursor: 1,
  }]);
  const first = h.internals();
  const before = [];
  const firstId = first.transformCallback(() => before.push('finished'));
  await first.invoke('plugin:event|listen', { event: 'bundle_download_finished', handler: firstId });
  await h.tick();
  await h.tick();
  assert.deepEqual(before, ['finished']);
  assert.equal([...h.storage.values()][0], '1');

  h.load();
  const second = h.internals();
  const after = [];
  const secondId = second.transformCallback(() => after.push('finished'));
  await second.invoke('plugin:event|listen', { event: 'bundle_download_finished', handler: secondId });
  await h.tick();
  assert.deepEqual(JSON.parse(h.calls[1].init.body), { cursor: 1 });
  await h.tick();
  assert.deepEqual(after, [], 'a reload must not redeliver already dispatched events');
});

test('bridge shim re-fetches pending events after a reload before dispatch', async () => {
  const event = { seq: 1, name: 'bundle_download_finished', payload: { ok: true } };
  const h = shimHarness([
    { events: [event], next_cursor: 1 },
    { events: [event], next_cursor: 1 },
  ]);
  await h.tick(); // poll only; the event is still pending
  assert.equal(h.storage.size, 0, 'cursor must not advance before dispatch');

  h.load();
  const internals = h.internals();
  const seen = [];
  const id = internals.transformCallback(() => seen.push('finished'));
  await internals.invoke('plugin:event|listen', { event: 'bundle_download_finished', handler: id });
  await h.tick();
  assert.deepEqual(JSON.parse(h.calls[1].init.body), { cursor: 0 });
  await h.tick();
  assert.deepEqual(seen, ['finished'], 'the reloaded page must receive the undelivered event');
});

test('a throwing listener does not stop later event delivery', async () => {
  const h = shimHarness([{
    events: [
      { seq: 1, name: 'bundle_download_progress', payload: { step: 1 } },
      { seq: 2, name: 'bundle_download_progress', payload: { step: 2 } },
    ],
    next_cursor: 2,
  }]);
  const internals = h.internals();
  const seen = [];
  let calls = 0;
  const id = internals.transformCallback((event) => {
    calls += 1;
    if (calls === 1) throw new Error('listener failure');
    seen.push(event.payload.step);
  });
  await internals.invoke('plugin:event|listen', { event: 'bundle_download_progress', handler: id });
  await h.tick();
  await h.tick();
  await h.tick();
  assert.equal(calls, 2);
  assert.deepEqual(seen, [2]);
  assert.equal(h.timers.size, 1, 'polling must continue after a listener error');
});

test('bridge shim stops polling on pagehide', async () => {
  const h = shimHarness();
  await h.tick();
  const before = h.calls.length;
  h.pageEvents.get('pagehide')();
  assert.equal(h.timers.size, 0);
  assert.equal(await h.tick(), false);
  assert.equal(h.calls.length, before);
});

test('bridge shim unlisten removes only the target callback', async () => {
  const h = shimHarness([{
    events: [{ seq: 1, name: 'bundle_download_started', payload: { engine: 'teratts' } }],
    next_cursor: 1,
  }]);
  const internals = h.internals();
  const kept = [];
  const dropped = [];
  const keptId = internals.transformCallback((event) => kept.push(event));
  const droppedId = internals.transformCallback((event) => dropped.push(event));
  await internals.invoke('plugin:event|listen', { event: 'bundle_download_started', handler: keptId });
  await internals.invoke('plugin:event|listen', { event: 'bundle_download_started', handler: droppedId });
  await internals.invoke('plugin:event|unlisten', {
    event: 'bundle_download_started',
    eventId: droppedId,
  });
  assert.equal(internals.listeners.get('bundle_download_started').size, 1);
  await h.tick();
  await h.tick();
  assert.equal(kept.length, 1);
  assert.equal(dropped.length, 0);
  h.sandbox.window.__TAURI_EVENT_PLUGIN_INTERNALS__.unregisterListener(
    'bundle_download_started', keptId,
  );
  assert.equal(internals.callbacks.has(keptId), false);
});

test('preview-scroll checks the receiver by relative position', () => {
  const source = { scrollTop: 500, range: 1000 };
  const target = { scrollTop: 800, range: 1600 };
  const mirror = assertMirrored(source, target, 'fixture');
  assert.equal(mirror.expected, 800);
  assert.equal(mirror.error, 0);
  assert.equal(mirror.sourceRatio, 0.5);
  assert.equal(mirror.targetRatio, 0.5);
  assert.throws(
    () => assertMirrored(source, { scrollTop: 400, range: 1600 }, 'drifted'),
    /drifted/,
  );
  assert.throws(
    () => assertMirrored({ scrollTop: 0, range: 0 }, target, 'flat'),
    /overflow/,
  );
});

test('harness requires explicit task endpoints', async () => {
  const names = ['E2E_APP_URL', 'E2E_CDP_URL', 'E2E_BRIDGE_URL'];
  const saved = names.map((name) => process.env[name]);
  try {
    for (const name of names) delete process.env[name];
    await assert.rejects(openScenario('no-endpoints'), /E2E_CDP_URL is required/);
    assert.throws(() => bridgeShimSource(), /E2E_BRIDGE_URL is required/);
  } finally {
    for (const [index, name] of names.entries()) {
      if (saved[index] === undefined) delete process.env[name];
      else process.env[name] = saved[index];
    }
  }
});

test('cdp times out hung commands and rejects pending work on close', async () => {
  const listeners = new Map();
  const ws = {
    addEventListener(type, listener) { listeners.set(type, listener); },
    send() {},
    close() {},
  };
  const cdp = new Cdp(ws, { timeoutMs: 25 });
  await assert.rejects(cdp.send('Runtime.evaluate', {}), /timed out/);
  const pending = cdp.send('Runtime.evaluate', {}, { timeoutMs: 5000 });
  listeners.get('close')();
  await assert.rejects(pending, /closed/);
  await assert.rejects(cdp.send('Runtime.evaluate'), /closed/);
});

test('cdp waitForReady retries while the reloaded target is navigating', async () => {
  const cdp = Object.create(Cdp.prototype);
  const answers = [
    new Error('{"code":-32000,"message":"Inspected target navigated or closed"}'),
    'loading',
    'complete',
  ];
  cdp.evaluate = async () => {
    const next = answers.shift();
    if (next instanceof Error) throw next;
    return next;
  };
  await cdp.waitForReady();
  assert.equal(answers.length, 0);
});

test('cdp deletes the tab created by /json/new', async () => {
  const originalFetch = globalThis.fetch;
  const originalWebSocket = globalThis.WebSocket;
  const calls = [];
  globalThis.fetch = async (url, init) => {
    calls.push({ url, method: init?.method });
    if (url.includes('/json/new')) {
      return {
        json: async () => ({
          id: 'tab-42',
          webSocketDebuggerUrl: 'ws://127.0.0.1:9224/devtools/page/tab-42',
        }),
      };
    }
    return { ok: true };
  };
  globalThis.WebSocket = class {
    constructor() {
      this.closed = false;
      setTimeout(() => this.onOpen?.(), 0);
    }
    addEventListener(type, listener) {
      if (type === 'open') this.onOpen = listener;
    }
    close() {
      this.closed = true;
    }
    send() {}
  };
  try {
    const cdp = await Cdp.attach(
      'http://127.0.0.1:9224', 'http://127.0.0.1:1430',
    );
    assert.equal(cdp.targetId, 'tab-42');
    await cdp.close();
    assert.deepEqual(calls.map((call) => call.url), [
      'http://127.0.0.1:9224/json/new?http%3A%2F%2F127.0.0.1%3A1430',
      'http://127.0.0.1:9224/json/close/tab-42',
    ]);
    assert.equal(cdp.ws.closed, true);
  } finally {
    globalThis.fetch = originalFetch;
    globalThis.WebSocket = originalWebSocket;
  }
});

test('step waits for modal transitions before the screenshot', async () => {
  const dir = await mkdtemp(path.join(os.tmpdir(), 'ruvox-step-'));
  const calls = [];
  const cdp = {
    evaluate: async (expression) => {
      const dialog = expression.includes('mantine-Modal-dropdown');
      calls.push(dialog ? 'dialog' : 'metrics');
      return dialog ? true : { boxes: [], overlaps: [] };
    },
    screenshot: async (file) => {
      calls.push('screenshot');
      await writeFile(file, Buffer.from('png'));
    },
  };
  const state = { cdp, dir, manifest: { steps: [] } };
  assert.deepEqual(
    await step(state, 'dialog', 'Открывает диалог и ждёт его готовность.', () => ({ opened: true })),
    { opened: true },
  );
  assert.equal(state.manifest.steps[0].description, 'Открывает диалог и ждёт его готовность.');
  assert.deepEqual(calls, ['metrics', 'dialog', 'screenshot']);
});

test('manifest records browser version and OS', async () => {
  await mkdir(path.join(ROOT, 'tmp'), { recursive: true });
  const root = await mkdtemp(path.join(ROOT, 'tmp', 'ruvox-manifest-'));
  const originalFetch = globalThis.fetch;
  const originalAttach = Cdp.attach;
  const saved = ['E2E_CDP_URL', 'E2E_APP_URL', 'E2E_BRIDGE_URL', 'E2E_ARTIFACTS']
    .map((name) => process.env[name]);
  globalThis.fetch = async () => ({ ok: true });
  Cdp.attach = async () => ({
    send: async (method) => method === 'Browser.getVersion'
      ? { product: 'HeadlessChrome/140.0.0.0' }
      : {},
    evaluate: async (expression) => expression.includes('document.readyState')
      ? 'complete'
      : { width: 800, height: 600 },
    waitForReady: async () => {},
  });
  process.env.E2E_CDP_URL = 'http://127.0.0.1:9226';
  process.env.E2E_APP_URL = 'http://127.0.0.1:1432';
  process.env.E2E_BRIDGE_URL = 'http://127.0.0.1:17894';
  process.env.E2E_ARTIFACTS = root;
  try {
    const { manifest } = await openScenario('preview-scroll', {
      title: 'Проверка сценария',
      description: 'Описание сценария для галереи.',
    });
    assert.equal(manifest.browser_version, '140.0.0.0');
    assert.match(manifest.os, /^(linux|darwin|win32) /);
    assert.equal(manifest.app_url, 'http://127.0.0.1:1432');
    assert.equal(manifest.title, 'Проверка сценария');
    assert.equal(manifest.description, 'Описание сценария для галереи.');
  } finally {
    globalThis.fetch = originalFetch;
    Cdp.attach = originalAttach;
    for (const [index, name] of ['E2E_CDP_URL', 'E2E_APP_URL', 'E2E_BRIDGE_URL', 'E2E_ARTIFACTS'].entries()) {
      if (saved[index] === undefined) delete process.env[name];
      else process.env[name] = saved[index];
    }
    await rm(root, { recursive: true, force: true });
  }
});

test('empty environment overrides fall back and unsafe scratch paths are rejected', () => {
  const name = 'E2E_TEST_EMPTY_VALUE';
  const saved = process.env[name];
  process.env[name] = '   ';
  try {
    assert.equal(env(name, 'fallback'), 'fallback');
  } finally {
    if (saved === undefined) delete process.env[name];
    else process.env[name] = saved;
  }
  assert.throws(() => assertArtifactsRoot(ROOT), /must stay inside/);
  assert.throws(
    () => assertArtifactsRoot(path.join(ROOT, 'artifacts', 'e2e')),
    /must stay inside/,
  );
  assert.equal(
    assertArtifactsRoot(path.join(TMP_ROOT, 'e2e-test')),
    path.join(TMP_ROOT, 'e2e-test'),
  );
  assert.throws(() => assertDataDir(TMP_ROOT), /must stay inside/);
  assert.equal(
    assertDataDir(path.join(TMP_ROOT, 'e2e-test', 'data')),
    path.join(TMP_ROOT, 'e2e-test', 'data'),
  );
});

test('finishScenario never reports an errored or empty run as pass', async () => {
  const dir = await mkdtemp(path.join(os.tmpdir(), 'ruvox-finish-'));
  const makeState = () => ({
    dir,
    cdp: { close: async () => {} },
    manifest: { steps: [] },
  });
  try {
    const failed = await finishScenario(makeState(), new Error('outside a step'));
    assert.equal(failed.result, 'fail');
    assert.equal(failed.error, 'outside a step');
    const empty = await finishScenario(makeState());
    assert.equal(empty.result, 'fail');
    assert.equal(empty.steps.length, 0);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test('gallery renders a failed zero-step scenario instead of aborting', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'ruvox-gallery-failed-'));
  const scenario = path.join(root, 'first-run');
  await mkdir(scenario, { recursive: true });
  const manifestPath = path.join(scenario, 'manifest.json');
  const base = {
    scenario: 'first-run',
    title: 'Первый запуск',
    description: 'Упал до первого шага.',
    result: 'fail',
    error: 'prompt never appeared',
    steps: [],
  };
  try {
    await writeFile(manifestPath, JSON.stringify(base));
    const { renderGallery } = await import('./gallery.mjs');
    const result = await renderGallery({ root });
    assert.equal(result.scenarios, 1);
    const html = await readFile(path.join(root, 'index.html'), 'utf8');
    assert.match(html, /Ошибка сценария: prompt never appeared/);
    const markdown = await readFile(path.join(root, 'llm.md'), 'utf8');
    assert.match(markdown, /Ошибка сценария: prompt never appeared/);

    await writeFile(manifestPath, JSON.stringify({ ...base, result: 'pass', error: undefined }));
    await assert.rejects(renderGallery({ root }), /manifest\.steps is empty/);
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
