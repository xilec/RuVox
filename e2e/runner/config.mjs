// Shared paths and environment helpers for the E2E runner.
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
export const env = (name, fallback) => process.env[name] ?? fallback;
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

/** Artifact root for one run: artifacts/e2e/<label>/<scenario>/... */
export function defaultArtifactsRoot() {
  const label = process.env.E2E_RUN_LABEL ?? currentCommit();
  return path.join(ROOT, 'artifacts', 'e2e', label);
}
