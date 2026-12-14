import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { test } from 'node:test';
import { startChannelServer } from '../fixtures/channel-server.mjs';
import { readFixture, waitForBridge } from './models-dialog.mjs';

test('models scenario derives its expectations from the served channel', async () => {
  const { server, base, fixtures } = await startChannelServer();
  try {
    const expected = await readFixture(`${base}/`);
    assert.equal(expected.channelUrl, `${base}/channels/teratts.json`);
    assert.equal(expected.channel.asset, 'teratts');
    assert.equal(expected.channel.bundle_version, '1');
    assert.deepEqual(expected.manifestBytes, fixtures.manifest);
    assert.deepEqual(expected.payload, fixtures.payload);
    assert.equal(expected.file.path, 'models/a.bin');
  } finally {
    server.close();
  }
});

test('models scenario reports a missing channel base instead of guessing', async () => {
  await assert.rejects(readFixture(''), /E2E_CHANNEL_BASE is required/);
});

test('models scenario waits for a live bridge before navigating', async () => {
  const calls = [];
  const server = createServer((request, response) => {
    calls.push(request.url);
    response.writeHead(200, { 'content-type': 'application/json' });
    response.end('{"engine":"teratts"}');
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  try {
    const { port } = server.address();
    await waitForBridge(`http://127.0.0.1:${port}/`);
    assert.deepEqual(calls, ['/invoke']);
  } finally {
    server.close();
  }
  await assert.rejects(waitForBridge('http://127.0.0.1:1', 200), /bridge is not reachable/);
});
