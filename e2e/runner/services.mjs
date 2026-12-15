// Shared service orchestration for every E2E scenario: Xvfb, Vite, headless
// Chrome, the real app with the bridge, the local channel and the import page.
// Scenarios use their own ports and scratch/data directories; nothing touches
// the user's display, clipboard or running app.
import { execFileSync, spawn } from 'node:child_process';
import {
  closeSync,
  existsSync,
  mkdtempSync,
  mkdirSync,
  openSync,
  readdirSync,
  rmSync,
  statSync,
} from 'node:fs';
import { mkdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { createServer } from 'node:http';
import path from 'node:path';

import { assertDataDir, env, ROOT } from './config.mjs';
import { sleep, waitForService, waitUntil } from './wait.mjs';

const CHROME_NAMES = ['chromium', 'google-chrome', 'chromium-browser'];

/** Merge env overrides; undefined values remove the variable from the base. */
function cleanEnv(overrides, base = process.env) {
  const merged = { ...base };
  for (const [name, value] of Object.entries(overrides ?? {})) {
    if (value === undefined) delete merged[name];
    else merged[name] = value;
  }
  return merged;
}

export function findChrome() {
  if (process.env.E2E_CHROME) return process.env.E2E_CHROME;
  for (const name of CHROME_NAMES) {
    try {
      const found = execFileSync('which', [name], {
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'ignore'],
      }).trim();
      if (found) return found;
    } catch {
      // Try the next name.
    }
  }
  const store = '/nix/store';
  if (existsSync(store)) {
    const entries = readdirSync(store)
      .filter((name) => /-chromium-\d/.test(name))
      .sort()
      .reverse();
    for (const entry of entries) {
      const binary = path.join(store, entry, 'bin', 'chromium');
      if (existsSync(binary) && statSync(binary).isFile()) return binary;
    }
  }
  throw new Error('no Chrome/Chromium found; set E2E_CHROME to its binary');
}

/** Build the bridge-enabled app once; incremental cargo builds are cheap. */
export async function ensureAppBinary({ logDir = path.join(ROOT, 'tmp', 'e2e', 'build') } = {}) {
  if (process.env.E2E_APP_BIN) return process.env.E2E_APP_BIN;
  const target = env('CARGO_TARGET_DIR', path.join(ROOT, 'target'));
  const binary = path.join(
    target,
    'debug',
    process.platform === 'win32' ? 'ruvox-tauri.exe' : 'ruvox-tauri',
  );
  if (process.env.E2E_SKIP_BUILD === '1') {
    if (!existsSync(binary)) {
      throw new Error(`E2E_SKIP_BUILD=1 but the app binary is missing: ${binary}`);
    }
    return binary;
  }

  mkdirSync(logDir, { recursive: true });
  const logPath = path.join(logDir, 'cargo-build.log');
  const log = openSync(logPath, 'a');
  process.stdout.write('e2e: building the app with the e2e-bridge feature\n');
  try {
    await new Promise((resolve, reject) => {
      const child = spawn(
        'cargo',
        [
          'build',
          '--manifest-path',
          path.join(ROOT, 'src-tauri', 'Cargo.toml'),
          '--features',
          'e2e-bridge',
        ],
        { cwd: ROOT, env: process.env, stdio: ['ignore', log, log] },
      );
      child.on('error', reject);
      child.on('exit', (code) => {
        if (code === 0) resolve();
        else reject(new Error(`cargo build failed (exit ${code}); see ${logPath}`));
      });
    });
  } finally {
    closeSync(log);
  }
  if (!existsSync(binary)) {
    throw new Error(`cargo build finished but the app binary is missing: ${binary}`);
  }
  return binary;
}


export async function bridgeInvoke(bridgeUrl, cmd, args = {}, { timeoutMs = 30_000 } = {}) {
  const response = await fetch(`${bridgeUrl}/invoke`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ cmd, args }),
    signal: AbortSignal.timeout(timeoutMs),
  });
  const value = await response.json();
  if (!response.ok) throw new Error(`${cmd}: ${JSON.stringify(value)}`);
  return value;
}

export async function resetDataDir(dataDir) {
  const target = assertDataDir(dataDir);
  if (env('E2E_KEEP_DATA', '0') !== '1') {
    await rm(target, { recursive: true, force: true });
  }
  await mkdir(target, { recursive: true });
  return target;
}

export async function startImportServer(portNumber) {
  const server = createServer((req, res) => {
    if (req.url === '/article.html') {
      res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
      res.end(
        '<!doctype html><html lang="ru"><body><article><h1>Статья с локального сервера</h1><p>Текст статьи для импорта по ссылке.</p></article></body></html>',
      );
      return;
    }
    res.writeHead(404).end('not found');
  });
  await new Promise((resolve) => server.listen(portNumber, '127.0.0.1', resolve));
  return server;
}

function onceExit(child) {
  if (!child.pid || child.exitCode !== null || child.signalCode !== null) return Promise.resolve(true);
  return new Promise((resolve) => {
    child.once('exit', () => resolve(true));
  });
}

function signalGroup(child, signal) {
  if (!child.pid) return;
  try {
    if (process.platform === 'win32') child.kill(signal);
    else process.kill(-child.pid, signal);
  } catch {
    try {
      child.kill(signal);
    } catch {
      // Already gone.
    }
  }
}

export class Services {
  constructor({ name, scratch }) {
    this.name = name;
    this.scratch = scratch;
    this.children = [];
    this.servers = [];
    mkdirSync(path.join(scratch, 'logs'), { recursive: true });
  }

  adoptServer(server) {
    this.servers.push(server);
    return server;
  }

  launch(name, command, args, options = {}) {
    const logPath = path.join(this.scratch, 'logs', `${name}.log`);
    const log = openSync(logPath, 'a');
    const childEnv = options.envOnly
      ? cleanEnv(options.env, {})
      : cleanEnv({ ...process.env, ...(options.env ?? {}) });
    const child = spawn(command, args, {
      cwd: options.cwd ?? ROOT,
      env: childEnv,
      stdio: ['ignore', log, log],
      detached: process.platform !== 'win32',
    });
    child.on('error', (error) => {
      process.stderr.write(`${this.name}: ${name}: ${error.message}\n`);
    });
    this.children.push({ child, name, log, logPath });
    return child;
  }

  async startXvfb(display, { width = 1280, height = 900 } = {}) {
    if (env('E2E_XVFB', 'auto') === 'external') return;
    const number = /^:(\d+)$/.exec(display)?.[1];
    if (!number) {
      throw new Error(
        `E2E_DISPLAY must be a local :N display for the built-in Xvfb, got ${display}; ` +
          'set E2E_XVFB=external to use an existing display',
      );
    }
    // Xvfb cannot create /tmp/.X11-unix without root; sandboxes and minimal
    // containers often lack it, so create the socket directory first.
    mkdirSync('/tmp/.X11-unix', { recursive: true, mode: 0o1777 });
    const socket = `/tmp/.X11-unix/X${number}`;
    if (existsSync(socket)) {
      throw new Error(
        `display ${display} is already in use (${socket} exists); ` +
          'choose another E2E_DISPLAY or set E2E_XVFB=external',
      );
    }
    // Xvfb must not inherit the dev shell's LD_LIBRARY_PATH: its EGL probe
    // then aborts on the host's NVIDIA driver. A minimal environment keeps
    // the virtual display alive and independent of the desktop session.
    this.launch(
      'xvfb',
      'Xvfb',
      [display, '-screen', '0', `${width}x${height}x24`, '-nolisten', 'tcp'],
      {
        envOnly: true,
        env: {
          PATH: env('PATH', '/usr/bin:/bin'),
          HOME: env('HOME', '/tmp'),
          XDG_RUNTIME_DIR: env('XDG_RUNTIME_DIR', '/tmp'),
        },
      },
    );
    this.displaySocket = socket;
    await waitUntil(`Xvfb ${display}`, () => existsSync(socket), {
      timeoutMs: 10_000,
      intervalMs: 100,
    });
    await sleep(100);
  }

  async startVite(vitePort) {
    this.launch('vite', path.join(ROOT, 'node_modules', '.bin', 'vite'), [
      '--port',
      String(vitePort),
      '--strictPort',
      '--host',
      '127.0.0.1',
    ]);
    await waitForService('Vite frontend', `http://127.0.0.1:${vitePort}`, {
      timeoutMs: 60_000,
    });
  }

  async startChrome({ cdpPort, profileDir, width = 1280, height = 900 }) {
    await rm(profileDir, { recursive: true, force: true });
    // Keep Chrome away from the user's HOME: without this it reads and tries
    // to lock ~/.config/chromium and ~/.pki/nssdb, which is both noisy in the
    // logs and a real touch of the desktop profile.
    const home = path.resolve(profileDir, 'home');
    // Chrome's process-singleton socket lives in TMPDIR and Linux caps its
    // path at ~107 bytes; a TMPDIR inside a deep worktree makes startup fail.
    const chromeTmp = mkdtempSync(path.join(tmpdir(), 'ruvox-e2e-'));
    this.chromeTmp = chromeTmp;
    const runtimeDir = path.join(chromeTmp, 'run');
    const tmpDir = path.join(chromeTmp, 'tmp');
    mkdirSync(runtimeDir, { recursive: true, mode: 0o700 });
    mkdirSync(tmpDir, { recursive: true });
    mkdirSync(path.join(home, '.config'), { recursive: true });
    mkdirSync(path.join(home, '.cache'), { recursive: true });
    mkdirSync(path.join(home, '.local', 'share'), { recursive: true });
    mkdirSync(path.join(home, '.local', 'state'), { recursive: true });
    this.launch(
      'chrome',
      findChrome(),
      [
        '--headless=new',
        '--no-sandbox',
        '--disable-gpu',
        '--disable-dev-shm-usage',
        '--no-first-run',
        '--no-default-browser-check',
        '--disable-crash-reporter',
        `--window-size=${width},${height}`,
        `--remote-debugging-port=${cdpPort}`,
        `--user-data-dir=${profileDir}`,
        'about:blank',
      ],
      {
        env: {
          DISPLAY: undefined,
          WAYLAND_DISPLAY: undefined,
          HOME: home,
          XDG_CONFIG_HOME: path.join(home, '.config'),
          XDG_CACHE_HOME: path.join(home, '.cache'),
          XDG_DATA_HOME: path.join(home, '.local', 'share'),
          XDG_STATE_HOME: path.join(home, '.local', 'state'),
          XDG_RUNTIME_DIR: runtimeDir,
          TMPDIR: tmpDir,
        },
      },
    );
    await waitForService('Chrome CDP', `http://127.0.0.1:${cdpPort}/json/version`, {
      timeoutMs: 60_000,
    });
  }

  async startApp({
    binary,
    bridgePort,
    dataDir,
    display,
    channelBase,
    extraEnv = {},
  }) {
    const bridgeUrl = `http://127.0.0.1:${bridgePort}`;
    const child = this.launch('app', binary, [], {
      env: {
        RUVOX_DATA_DIR: dataDir,
        RUVOX_E2E_BRIDGE_PORT: String(bridgePort),
        ...(channelBase ? { RUVOX_MODEL_CHANNEL_BASE: channelBase } : {}),
        DISPLAY: display,
        WAYLAND_DISPLAY: undefined,
        ...extraEnv,
      },
    });
    let exited = null;
    child.once('exit', (code, signal) => {
      exited = { code, signal };
    });
    const deadline = Date.now() + 180_000;
    for (;;) {
      if (exited) {
        throw new Error(
          `app exited before the bridge answered: code=${exited.code} signal=${exited.signal}; ` +
            `see ${path.join(this.scratch, 'logs', 'app.log')}`,
        );
      }
      try {
        const config = await bridgeInvoke(bridgeUrl, 'get_config', {}, { timeoutMs: 10_000 });
        if (typeof config.engine === 'string') return config;
      } catch {
        // Not listening yet.
      }
      if (Date.now() >= deadline) {
        throw new Error(
          `real bridge did not answer within 180 s; see ${path.join(this.scratch, 'logs', 'app.log')}`,
        );
      }
      await sleep(250);
    }
  }

  /** Stop owned services when the scenario process is interrupted. */
  installSignalCleanup() {
    if (this.signalHandlers) return;
    let stopping = false;
    const handle = (signal) => {
      if (stopping) return;
      stopping = true;
      process.stderr.write(`${this.name}: ${signal}, stopping services\n`);
      this.stop().catch(() => {}).finally(() => process.exit(signal === 'SIGINT' ? 130 : 143));
    };
    this.signalHandlers = handle;
    process.once('SIGINT', handle);
    process.once('SIGTERM', handle);
  }

  async stop() {
    for (const entry of this.children.slice().reverse()) {
      const { child, name, log } = entry;
      if (child.exitCode === null && child.signalCode === null) {
        signalGroup(child, 'SIGTERM');
        const exited = await Promise.race([onceExit(child), sleep(5000).then(() => false)]);
        if (!exited) {
          signalGroup(child, 'SIGKILL');
          await Promise.race([onceExit(child), sleep(1000)]);
        }
        process.stdout.write(`${this.name}: stopped ${name}\n`);
      }
      try {
        closeSync(log);
      } catch {
        // Already closed.
      }
    }
    if (this.displaySocket) {
      rmSync(this.displaySocket, { force: true });
      this.displaySocket = null;
    }
    if (this.chromeTmp) {
      rmSync(this.chromeTmp, { recursive: true, force: true });
      this.chromeTmp = null;
    }
    for (const server of this.servers.splice(0).reverse()) {
      await new Promise((resolve) => server.close(resolve));
    }
    this.children = [];
  }
}
