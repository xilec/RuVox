import assert from 'node:assert/strict';
import { test } from 'node:test';
import { startChannelServer } from '../fixtures/channel-server.mjs';
import { readFixture } from './models-dialog.mjs';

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
