import assert from 'node:assert/strict';
import { mkdtemp, readFile, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import vm from 'node:vm';
import { bridgeShimSource } from './harness.mjs';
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
