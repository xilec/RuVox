// Runs every live E2E scenario sequentially, then builds the review gallery.
// Used by `just e2e` and by the local pre-release checklist.
import { spawn } from 'node:child_process';
import { mkdir, rm } from 'node:fs/promises';
import path from 'node:path';

import { assertArtifactsRoot, currentCommit, defaultArtifactsRoot, env, ROOT } from './config.mjs';
import { renderGallery } from './gallery.mjs';
import { ensureAppBinary } from './services.mjs';

const ALL_SCENARIOS = [
  'smoke',
  'settings-engine',
  'models-dialog',
  'preview-scroll',
  'use-cases',
  'first-run',
];
const selected = env('E2E_SCENARIOS', '')
  .split(',')
  .map((name) => name.trim())
  .filter(Boolean);
const scenarios = selected.length > 0 ? selected : ALL_SCENARIOS;
const root = assertArtifactsRoot(env('E2E_ARTIFACTS', defaultArtifactsRoot()));
const commit = env('E2E_COMMIT', currentCommit());

if (env('E2E_KEEP_ARTIFACTS', '0') !== '1') {
  await rm(root, { recursive: true, force: true });
}
await mkdir(root, { recursive: true });

const binary = await ensureAppBinary({ logDir: path.join(root, 'logs') });
const results = [];
let currentChild = null;
let interrupted = null;

// Scenarios stop their own services on a signal; run-all forwards the signal to
// the running scenario and waits for that cleanup before exiting.
const onSignal = (signal) => {
  if (interrupted) return;
  interrupted = signal;
  if (currentChild && currentChild.exitCode === null && currentChild.signalCode === null) {
    currentChild.kill('SIGTERM');
  } else {
    process.exit(signal === 'SIGINT' ? 130 : 143);
  }
};
process.on('SIGINT', onSignal);
process.on('SIGTERM', onSignal);
for (const scenario of scenarios) {
  if (interrupted) break;
  const script = path.join(ROOT, 'e2e', 'runner', `${scenario}.mjs`);
  process.stdout.write(`\ne2e: ${scenario}\n`);
  const exitCode = await new Promise((resolve) => {
    const child = spawn(process.execPath, [script], {
      cwd: ROOT,
      env: {
        ...process.env,
        E2E_APP_BIN: binary,
        E2E_ARTIFACTS: root,
        E2E_COMMIT: commit,
      },
      stdio: 'inherit',
    });
    currentChild = child;
    child.on('error', (error) => {
      currentChild = null;
      process.stderr.write(`e2e: failed to start ${scenario}: ${error.message}\n`);
      resolve(1);
    });
    child.on('exit', (code, signal) => {
      currentChild = null;
      resolve(code ?? (signal ? 1 : 0));
    });
  });
  results.push({ scenario, exitCode });
}

let gallery = null;
if (!interrupted) {
  try {
    gallery = await renderGallery({ root });
  } catch (error) {
    process.stderr.write(`e2e: gallery failed: ${error.message}\n`);
    process.exitCode = 1;
  }
}
process.stdout.write('\nE2E summary:\n');
for (const { scenario, exitCode } of results) {
  process.stdout.write(`  ${exitCode === 0 ? 'ok  ' : 'FAIL'} ${scenario}\n`);
}
if (gallery) {
  process.stdout.write(`gallery: ${gallery.htmlPath}\n`);
  process.stdout.write(`llm:     ${gallery.markdownPath}\n`);
} else {
  process.stdout.write('gallery: not rendered\n');
}
if (interrupted) {
  process.exitCode = interrupted === 'SIGINT' ? 130 : 143;
} else if (results.some(({ exitCode }) => exitCode !== 0)) {
  process.exitCode = 1;
}
process.off('SIGINT', onSignal);
process.off('SIGTERM', onSignal);
