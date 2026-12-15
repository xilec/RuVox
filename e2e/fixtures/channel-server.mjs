// Local stand-in for the published model channel used by E2E runs.
// Serves tiny verified model bundles so no real 410 MB download happens.
// TeraTTS is present by default; the Silero channel and a newer TeraTTS
// version can be enabled by the scenario at runtime.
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
  const sileroManifest = Buffer.from(
    JSON.stringify({
      format_version: 1,
      model_id: 'e2e-silero',
      opset: 19,
      export_date_utc: '2026-01-01T00:00:00Z',
      files: [
        {
          path: 'models/a.bin',
          size: payload.length,
          sha256: sha256(payload),
        },
      ],
    }),
  );

  return {
    payload,
    manifest,
    sileroManifest,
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
  let terattsVersion = '1';
  let sileroEnabled = false;

  const terattsManifest = () => {
    if (terattsVersion === '1') return fixtures.manifest;
    const manifest = JSON.parse(fixtures.manifest.toString());
    manifest.bundle_version = Number(terattsVersion);
    return Buffer.from(JSON.stringify(manifest));
  };

  const server = createServer((req, res) => {
    const path = new URL(req.url ?? '/', 'http://localhost').pathname;
    let body;
    if (path === '/channels/teratts.json') {
      const manifest = terattsManifest();
      const channel = JSON.parse(fixtures.channel.toString());
      channel.bundle_version = terattsVersion;
      channel.manifest_url = `${base}/bundles/teratts/manifest.json`;
      channel.manifest_sha256 = sha256(manifest);
      channel.size_bytes = manifest.length;
      body = Buffer.from(JSON.stringify(channel));
    } else if (path === '/channels/silero_native.json' && sileroEnabled) {
      body = Buffer.from(
        JSON.stringify({
          format_version: 1,
          asset: 'silero_native',
          bundle_version: '1',
          manifest_url: `${base}/bundles/silero_native/manifest.json`,
          manifest_sha256: sha256(fixtures.sileroManifest),
          size_bytes: fixtures.sileroManifest.length,
        }),
      );
    } else if (path === '/bundles/teratts/manifest.json') {
      body = terattsManifest();
    } else if (path === '/bundles/teratts/models__a.bin') {
      body = fixtures.payload;
    } else if (path === '/bundles/silero_native/manifest.json' && sileroEnabled) {
      body = fixtures.sileroManifest;
    } else if (path === '/bundles/silero_native/models/a.bin' && sileroEnabled) {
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
      resolve({
        server,
        base,
        fixtures,
        enableSilero() {
          sileroEnabled = true;
        },
        setTerattsVersion(version) {
          terattsVersion = String(version);
        },
      });
    });
  });
}

if (process.argv[1]?.endsWith('channel-server.mjs')) {
  const { base } = await startChannelServer(Number(process.argv[2] ?? 0));
  console.log(base);
}
