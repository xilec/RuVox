// Shared paths and environment helpers for the E2E runner.
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
export const ARTIFACTS_ROOT = path.join(ROOT, 'artifacts', 'e2e');
export const TMP_ROOT = path.join(ROOT, 'tmp');

// Scenarios that do not use the model channel point at a closed loopback port
// so their startup probe never reaches the real GitHub channel.
export const OFFLINE_CHANNEL_BASE = 'http://127.0.0.1:1/channels';

// An empty override is a common shell/CI mistake: treat it as unset instead of
// resolving `''` to the current working directory.
export const env = (name, fallback) => {
  const value = process.env[name];
  return value === undefined || value.trim() === '' ? fallback : value;
};
export const port = (name, fallback) => Number(env(name, String(fallback)));

export function currentCommit() {
  try {
    return execFileSync('git', ['rev-parse', '--short', 'HEAD'], {
      cwd: ROOT,
      encoding: 'utf8',
    }).trim();
  } catch {
    return 'unknown';
  }
}

function isInside(base, target) {
  const relative = path.relative(path.resolve(base), path.resolve(target));
  return relative !== '' && !relative.startsWith('..') && !path.isAbsolute(relative);
}

/** Refuse to delete a path that is not strictly inside one of the scratch roots. */
export function assertInside(base, target, label) {
  const resolved = path.resolve(target);
  if (!isInside(base, resolved)) {
    throw new Error(`${label} must stay inside ${path.resolve(base)}, got ${resolved}`);
  }
  return resolved;
}

export function assertArtifactsRoot(target) {
  const resolved = path.resolve(target);
  if (!isInside(ARTIFACTS_ROOT, resolved) && !isInside(TMP_ROOT, resolved)) {
    throw new Error(
      `E2E_ARTIFACTS must stay inside ${ARTIFACTS_ROOT} or ${TMP_ROOT}; got ${resolved}`,
    );
  }
  return resolved;
}

export function assertDataDir(target) {
  return assertInside(TMP_ROOT, target, 'E2E_DATA_DIR');
}

/** Artifact root for one run: artifacts/e2e/<label>/<scenario>/... */
export function defaultArtifactsRoot() {
  const label = env('E2E_RUN_LABEL', currentCommit());
  return path.join(ARTIFACTS_ROOT, label);
}
