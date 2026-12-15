// Shared harness for E2E scenarios: CDP page, real IPC bridge shim,
// screenshot steps and layout metrics.
import { createHash } from 'node:crypto';
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { release as osRelease } from 'node:os';
import path from 'node:path';
import { Cdp } from './cdp.mjs';
import { assertArtifactsRoot, currentCommit, defaultArtifactsRoot, env } from './config.mjs';
import { waitFor, waitForService } from './wait.mjs';

// Several tasks run their own app, CDP endpoint and bridge at the same time.
// A silent default would drive another task's services, so every scenario
// must name its own endpoints explicitly.
const requiredUrl = (name) => {
  const value = process.env[name];
  if (!value) throw new Error(`${name} is required; set the task-specific URL`);
  return value;
};

/**
 * Injected before the app loads: replaces Tauri's IPC with the test bridge.
 * Event-plugin commands stay local, but the bundle download events are
 * polled from the bridge and replayed into those local listeners.
 */
export function bridgeShimSource(
  bridgeUrl = requiredUrl('E2E_BRIDGE_URL'),
) {
  // A fixture bundle finishes in milliseconds; one event per tick keeps its
  // progress bar on screen long enough for the scenario to observe it.
  const eventsIntervalMs = 40;
  const dispatchIntervalMs = 120;
  return `
window.__TAURI_INTERNALS__ = (() => {
  const callbacks = new Map();
  // Event name -> callback ids. The bridge only proxies app commands.
  const listeners = new Map();
  let nextCallback = 1;
  const transformCallback = (cb) => {
    const id = '__e2ecb' + nextCallback++;
    callbacks.set(id, cb);
    return id;
  };
  const unregisterCallback = (id) => {
    callbacks.delete(id);
    for (const ids of listeners.values()) ids.delete(id);
  };
  const runCallback = (id, payload) => {
    const cb = callbacks.get(id);
    if (cb) cb(payload);
  };
  const register = (event, id) => {
    if (!listeners.has(event)) listeners.set(event, new Set());
    listeners.get(event).add(id);
  };

  const eventsUrl = ${JSON.stringify(bridgeUrl)} + '/events';
  const cursorKey = 'e2e-bridge-events-cursor:' + eventsUrl;
  // The backend queue outlives a page reload. Keep the read position in the
  // tab so a fresh document does not replay the whole queue into new
  // listeners (which would fire duplicate install notifications).
  const readCursor = () => {
    try {
      const saved = sessionStorage.getItem(cursorKey);
      const value = Number(saved);
      return saved !== null && Number.isInteger(value) && value >= 0 ? value : 0;
    } catch { return 0; }
  };
  const writeCursor = (value) => {
    try { sessionStorage.setItem(cursorKey, String(value)); } catch {}
  };
  let cursor = readCursor();
  let pending = [];
  let stopped = false;
  let timer = null;
  let inFlight = false;

  const schedule = (delay) => {
    if (stopped || timer !== null) return;
    timer = setTimeout(tick, delay);
  };
  const dispatch = (event) => {
    const ids = listeners.get(event.name);
    if (ids) {
      for (const id of [...ids]) {
        try {
          runCallback(id, { id: event.seq, event: event.name, payload: event.payload });
        } catch (error) {
          try { console.error('e2e event listener failed', error); } catch {}
        }
      }
    }
    // Move the cursor only after delivery. A reload between poll and dispatch
    // then re-fetches the undelivered tail instead of losing those events.
    if (Number.isInteger(event.seq) && event.seq >= cursor) {
      cursor = event.seq;
      writeCursor(cursor);
    }
  };
  const stop = () => {
    stopped = true;
    if (timer !== null) clearTimeout(timer);
    timer = null;
    pending = [];
  };
  const poll = async () => {
    if (inFlight) return;
    inFlight = true;
    try {
      const response = await fetch(eventsUrl, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ cursor }),
        signal: AbortSignal.timeout(5_000),
      });
      if (response.ok) {
        const page = await response.json();
        const events = Array.isArray(page.events) ? page.events : [];
        for (const event of events) {
          if (Number.isInteger(event.seq) && event.seq > cursor) pending.push(event);
        }
      }
    } catch {
      // Bridge not ready or page closing: keep the cursor and retry.
    } finally {
      inFlight = false;
    }
  };
  async function tick() {
    timer = null;
    if (stopped) return;
    try {
      if (pending.length > 0) {
        dispatch(pending.shift());
        schedule(${dispatchIntervalMs});
        return;
      }
      await poll();
    } catch (error) {
      try { console.error('e2e event poll failed', error); } catch {}
    } finally {
      if (!stopped) schedule(pending.length > 0 ? ${dispatchIntervalMs} : ${eventsIntervalMs});
    }
  }
  if (typeof window !== 'undefined' && typeof window.addEventListener === 'function') {
    window.addEventListener('pagehide', stop);
  }
  schedule(0);

  return {
    invoke: async (cmd, args = {}) => {
      if (cmd === 'plugin:event|listen') {
        register(args.event, args.handler);
        return args.handler;
      }
      if (cmd === 'plugin:event|unlisten') {
        unregisterCallback(args.eventId);
        return null;
      }
      // The clipboard plugin has no Rust command to proxy. A scenario seeds
      // this value through CDP; the app still runs its real Add flow and the
      // real backend receives the resulting add_text_entry command.
      if (cmd === 'plugin:clipboard-manager|read_text') {
        const text = typeof window.__E2E_CLIPBOARD_TEXT__ === 'string'
          ? window.__E2E_CLIPBOARD_TEXT__ : '';
        if (!text) {
          throw { type: 'internal', code: 'clipboard.empty', params: [], message: 'E2E clipboard is empty' };
        }
        return text;
      }
      if (cmd === 'plugin:clipboard-manager|write_text') {
        window.__E2E_CLIPBOARD_TEXT__ = String(args.value ?? args.text ?? '');
        return null;
      }
      const response = await fetch(${JSON.stringify(bridgeUrl)} + '/invoke', {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ cmd, args }),
        signal: AbortSignal.timeout(30_000),
      });
      const body = await response.json();
      if (!response.ok) throw body;
      return body;
    },
    transformCallback,
    unregisterCallback,
    runCallback,
    callbacks,
    listeners,
    metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
  };
})();
window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
  unregisterListener: (_event, id) => window.__TAURI_INTERNALS__.unregisterCallback(id),
};
Object.defineProperty(navigator, 'clipboard', {
  configurable: true,
  value: {
    read: async () => {
      const html = window.__E2E_CLIPBOARD_HTML__;
      return html ? [{ types: ['text/html'], getData: (type) => type === 'text/html' ? html : '' }] : [];
    },
    readText: async () => window.__E2E_CLIPBOARD_TEXT__ ?? '',
    writeText: async (text) => { window.__E2E_CLIPBOARD_TEXT__ = String(text); },
  },
});
`;
}

export async function openScenario(name, { title = name, description = '' } = {}) {
  const cdpBase = requiredUrl('E2E_CDP_URL');
  const appUrl = requiredUrl('E2E_APP_URL');
  const bridgeUrl = requiredUrl('E2E_BRIDGE_URL');
  const artifactRoot = assertArtifactsRoot(env('E2E_ARTIFACTS', defaultArtifactsRoot()));
  const dir = path.join(artifactRoot, name);
  await rm(dir, { recursive: true, force: true });
  await mkdir(dir, { recursive: true });

  await waitForService("app frontend", appUrl);
  await waitForService("CDP endpoint", `${cdpBase}/json/version`);
  // A GET on /invoke gets 405; the bridge answers OPTIONS with 204 as soon as
  // it listens, so use the preflight to wait for it.
  await waitForService("E2E bridge", `${bridgeUrl}/invoke`, { init: { method: 'OPTIONS' } });
  const cdp = await Cdp.attach(cdpBase, appUrl);
  await cdp.send('Page.enable');
  await cdp.send('Runtime.enable');

  // The registration and the reload MUST be on the same CDP session: a second
  // runner call would lose the injected script before the page loads.
  const bridgeSource = bridgeShimSource(bridgeUrl);
  await cdp.send('Page.addScriptToEvaluateOnNewDocument', { source: bridgeSource });
  await cdp.send('Page.reload', { ignoreCache: true });
  await cdp.waitForReady();

  const version = await cdp.send('Browser.getVersion');
  const manifest = {
    scenario: name,
    title,
    description,
    started_at: new Date().toISOString(),
    app_url: appUrl,
    bridge_url: bridgeUrl,
    commit: env('E2E_COMMIT', currentCommit()),
    browser: 'chrome-cdp',
    browser_version: version.product.split('/').at(-1) ?? version.product,
    os: `${process.platform} ${osRelease()}`,
    viewport: await cdp.evaluate(
      '({ width: window.innerWidth, height: window.innerHeight })',
    ),
    steps: [],
  };
  return { cdp, dir, manifest };
}


/**
 * Dismiss the first-run bundle prompt when a fresh data root shows it. The
 * prompt is a Mantine Modal, so react-remove-scroll swallows wheel events on
 * the whole page while it is open; every scenario that scrolls must dismiss
 * it. Returns whether a prompt was actually visible.
 */
export async function dismissFirstRunPrompt(cdp, { timeoutMs = 5000 } = {}) {
  const prompt = `([...document.querySelectorAll('[role="dialog"]')].find((d) =>
    (d.textContent || '').includes('Движок по умолчанию') ||
    (d.textContent || '').includes('Скачать движок Silero')))`;
  let shown = true;
  try {
    await waitFor(cdp, `Boolean(${prompt})`, 'first-run prompt', { timeoutMs });
  } catch {
    shown = false;
  }
  if (!shown) return false;
  const dismissed = await cdp.evaluate(`(() => {
    const dialog = ${prompt};
    if (!dialog) return false;
    const close = dialog.querySelector('button.mantine-Modal-close')
      ?? dialog.querySelector('button[aria-label="Close"]')
      ?? dialog.querySelector('button[aria-label="Закрыть"]');
    if (!close) throw new Error('first-run prompt has no close control');
    close.click();
    return true;
  })()`);
  if (!dismissed) throw new Error('first-run prompt could not be closed');
  await waitFor(cdp, `!(${prompt}) ? true : null`, 'first-run prompt closed');
  return true;
}
export async function step(state, name, description, action) {
  if (typeof description !== 'string' || !description.trim()) {
    throw new Error(`${name}: a step description is required for the review gallery`);
  }
  if (typeof action !== 'function') {
    throw new Error(`${name}: a step action is required`);
  }
  const index = state.manifest.steps.length + 1;
  const png = path.join(state.dir, `${String(index).padStart(2, '0')}-${name}.png`);
  const metrics = await layoutMetrics(state.cdp);
  let result = 'ok';
  let detail = null;
  try {
    detail = (await action(state.cdp)) ?? null;
  } catch (error) {
    result = `error: ${error.message}`;
  }
  await waitForDialogTransition(state.cdp);
  await state.cdp.screenshot(png);
  const bytes = await readFile(png);
  state.manifest.steps.push({
    index,
    name,
    description,
    result,
    detail,
    screenshot: path.basename(png),
    sha256: createHash('sha256').update(bytes).digest('hex'),
    metrics,
  });
  if (result !== 'ok') throw new Error(`${name}: ${result}`);
  return detail;
}
// Mantine fades a modal in and out. A screenshot taken mid-transition
// shows a half-transparent dialog, so hold it until visible dialogs settle.
export const dialogSettledExpression = (timeoutMs = 2000) => `(async () => {
  const deadline = Date.now() + ${timeoutMs};
  const unsettled = () => Array.from(document.querySelectorAll(
    '[role="dialog"], .mantine-Modal-dropdown'
  )).filter((el) => {
    const style = getComputedStyle(el);
    const rect = el.getBoundingClientRect();
    // A dialog at opacity 0 is not painted yet or is already closing;
    // either way it cannot produce a half-transparent capture.
    return rect.width > 0 && rect.height > 0
      && style.display !== 'none' && style.visibility !== 'hidden'
      && style.opacity !== '0' && style.opacity !== '1';
  });
  while (unsettled().length > 0 && Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  return unsettled().length === 0;
})()`;

export async function waitForDialogTransition(cdp, timeoutMs = 2000) {
  return cdp.evaluate(dialogSettledExpression(timeoutMs));
}

export async function layoutMetrics(cdp) {
  return cdp.evaluate(`(() => {
    const nodes = Array.from(document.querySelectorAll(
      '[data-settings-field], [data-accent-mode], [role=option], button'
    )).filter((el) => {
      const r = el.getBoundingClientRect();
      return r.width > 0 && r.height > 0
        && getComputedStyle(el).visibility !== 'hidden';
    }).slice(0, 80);
    const boxes = nodes.map((el, index) => {
      const r = el.getBoundingClientRect();
      return {
        index,
        text: (el.textContent || '').trim().slice(0, 60),
        x: Math.round(r.x), y: Math.round(r.y),
        w: Math.round(r.width), h: Math.round(r.height),
        // A label wrapping its own control is not a layout defect: only
        // unrelated boxes intersecting each other count as an overlap.
        descendants: nodes
          .filter((other) => other !== el && el.contains(other))
          .map((other) => nodes.indexOf(other)),
      };
    });
    const overlaps = [];
    for (let i = 0; i < boxes.length; i++) {
      for (let j = i + 1; j < boxes.length; j++) {
        const a = boxes[i], b = boxes[j];
        if (a.descendants.includes(b.index) || b.descendants.includes(a.index)) continue;
        const ix = Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x));
        const iy = Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));
        if (ix > 2 && iy > 2 && a.text && b.text) {
          overlaps.push([a.text, b.text, ix * iy]);
        }
      }
    }
    return {
      boxes: boxes.map(({ index, descendants, ...box }) => box),
      overlaps: overlaps.slice(0, 20),
    };
  })()`);
}

export async function finishScenario(state, error = null) {
  state.manifest.finished_at = new Date().toISOString();
  state.manifest.result = !error
    && state.manifest.steps.length > 0
    && state.manifest.steps.every((s) => s.result === 'ok')
    ? 'pass'
    : 'fail';
  if (error) {
    state.manifest.error = error instanceof Error ? error.message : String(error);
  }
  await writeFile(
    path.join(state.dir, 'manifest.json'),
    `${JSON.stringify(state.manifest, null, 2)}\n`,
  );
  await state.cdp.close();
  return state.manifest;
}
