import assert from 'node:assert/strict';
import { mkdtemp, readFile, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import vm from 'node:vm';
import { bridgeShimSource, openScenario, step } from './harness.mjs';
import { Cdp } from './cdp.mjs';
import { assertMirrored, buildLongText } from './preview-scroll.mjs';
import { startChannelServer } from '../fixtures/channel-server.mjs';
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

test('gallery renders scenario artifacts', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'ruvox-gallery-'));
  const scenario = path.join(root, 'smoke');
  await (await import('node:fs/promises')).mkdir(scenario, { recursive: true });
  await writeFile(
    path.join(scenario, 'manifest.json'),
    JSON.stringify({
      scenario: 'smoke',
      result: 'pass',
      commit: 'abc',
      started_at: '2026-01-01T00:00:00Z',
      browser: 'chrome-cdp',
      steps: [
        {
          name: 'load',
          result: 'ok',
          screenshot: '01-load.png',
          detail: { chars: 5 },
        },
      ],
    }),
  );
  await writeFile(path.join(scenario, '01-load.png'), Buffer.from('png'));

  process.env.E2E_ARTIFACTS = root;
  await import('./gallery.mjs');
  const html = await readFile(path.join(root, 'index.html'), 'utf8');
  assert.match(html, /smoke — pass/);
  assert.match(html, /01-load\.png/);
  delete process.env.E2E_ARTIFACTS;
});


test('bridge shim routes app invokes and keeps Tauri events local', async () => {
  const calls = [];
  const sandbox = {
    window: {},
    navigator: {},
    fetch: async (url, init) => {
      calls.push({ url, init });
      return { ok: true, json: async () => ({ engine: 'teratts' }) };
    },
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
  assert.deepEqual(await step(state, 'dialog', () => ({ opened: true })), {
    opened: true,
  });
  assert.deepEqual(calls, ['metrics', 'dialog', 'screenshot']);
});

test('manifest records browser version and OS', async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'ruvox-manifest-'));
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
    const { manifest } = await openScenario('preview-scroll');
    assert.equal(manifest.browser_version, '140.0.0.0');
    assert.match(manifest.os, /^(linux|darwin|win32) /);
    assert.equal(manifest.app_url, 'http://127.0.0.1:1432');
  } finally {
    globalThis.fetch = originalFetch;
    Cdp.attach = originalAttach;
    for (const [index, name] of ['E2E_CDP_URL', 'E2E_APP_URL', 'E2E_BRIDGE_URL', 'E2E_ARTIFACTS'].entries()) {
      if (saved[index] === undefined) delete process.env[name];
      else process.env[name] = saved[index];
    }
  }
});
