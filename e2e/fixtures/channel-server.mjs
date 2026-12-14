// Local stand-in for the published model channel used by E2E runs.
// Serves a tiny verified TeraTTS bundle so no real 410 MB download happens.
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

export function buildFixtures() {
  const payload = Buffer.from('e2e model payload\n');
  const manifest = Buffer.from(
    JSON.stringify({
      format_version: 1,
      bundle_version: 1,
      model_id: 'e2e-test',
      model_version: '1',
      upstream_repo: 'e2e/fixture',
      upstream_revision: 'test',
      opset: 19,
      sample_rate: 44_100,
      created_at_utc: '2026-01-01T00:00:00Z',
      voices: [{ id: 'ru_m5', language: 'ru' }],
      files: [
        {
          path: 'models/a.bin',
          asset: 'models__a.bin',
          size: payload.length,
          sha256: sha256(payload),
        },
      ],
    }),
  );

  return {
    payload,
    manifest,
    channel: Buffer.from(
      JSON.stringify({
        format_version: 1,
        asset: 'teratts',
        bundle_version: '1',
        manifest_url: '/bundles/teratts/manifest.json',
        manifest_sha256: sha256(manifest),
        size_bytes: manifest.length,
      }),
    ),
  };
}

export function startChannelServer(port = 0) {
  const fixtures = buildFixtures();
  const server = createServer((req, res) => {
    const path = new URL(req.url ?? '/', 'http://localhost').pathname;
    let body;
    if (path === '/channels/teratts.json') {
      const channel = JSON.parse(fixtures.channel.toString());
      channel.manifest_url = `${base}/bundles/teratts/manifest.json`;
      body = Buffer.from(JSON.stringify(channel));
    } else if (path === '/bundles/teratts/manifest.json') {
      body = fixtures.manifest;
    } else if (path === '/bundles/teratts/models__a.bin') {
      body = fixtures.payload;
    } else {
      res.writeHead(404).end('not found');
      return;
    }
    res.writeHead(200, {
      'content-type': 'application/json',
      'content-length': body.length,
    });
    res.end(body);
  });

  let base = '';
  return new Promise((resolve) => {
    server.listen(port, '127.0.0.1', () => {
      const address = server.address();
      base = `http://127.0.0.1:${address.port}`;
      resolve({ server, base, fixtures });
    });
  });
}

if (process.argv[1]?.endsWith('channel-server.mjs')) {
  const { base } = await startChannelServer(Number(process.argv[2] ?? 0));
  console.log(base);
}
