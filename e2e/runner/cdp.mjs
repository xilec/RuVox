// Minimal CDP client for the E2E runner. Node 24 provides global WebSocket.
// Only the commands the runner uses are wrapped; no external dependency.
import { writeFile } from 'node:fs/promises';

const DEFAULT_TIMEOUT_MS = 30_000;

export class Cdp {
  constructor(ws, { cdpBase = '', targetId = null, timeoutMs = DEFAULT_TIMEOUT_MS } = {}) {
    this.ws = ws;
    this.cdpBase = cdpBase;
    this.targetId = targetId;
    this.timeoutMs = timeoutMs;
    this.nextId = 1;
    this.pending = new Map();
    this.events = [];
    this.closed = false;
    ws.addEventListener('message', (event) => {
      const message = JSON.parse(event.data);
      if (message.id && this.pending.has(message.id)) {
        const { resolve, reject, timer } = this.pending.get(message.id);
        clearTimeout(timer);
        this.pending.delete(message.id);
        if (message.error) reject(new Error(JSON.stringify(message.error)));
        else resolve(message.result);
      } else if (message.method) {
        this.events.push(message);
      }
    });
    const closeAll = (reason) => {
      if (this.closed) return;
      this.closed = true;
      for (const { reject, timer } of this.pending.values()) {
        clearTimeout(timer);
        reject(new Error(reason));
      }
      this.pending.clear();
    };
    ws.addEventListener('close', () => closeAll('CDP connection closed'));
    ws.addEventListener('error', () => closeAll('CDP connection failed'));
  }

  static async attach(cdpBase, url, { timeoutMs = DEFAULT_TIMEOUT_MS } = {}) {
    const target = await fetch(`${cdpBase}/json/new?${encodeURIComponent(url)}`, {
      method: 'PUT',
      signal: AbortSignal.timeout(timeoutMs),
    }).then((r) => r.json());
    const ws = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('CDP WebSocket did not open')), timeoutMs);
      ws.addEventListener('open', () => { clearTimeout(timer); resolve(); }, { once: true });
      ws.addEventListener('error', () => { clearTimeout(timer); reject(new Error('CDP WebSocket failed')); }, { once: true });
    });
    return new Cdp(ws, { cdpBase, targetId: target.id, timeoutMs });
  }

  send(method, params = {}, { timeoutMs = this.timeoutMs } = {}) {
    if (this.closed) return Promise.reject(new Error('CDP connection closed'));
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        if (!this.pending.has(id)) return;
        this.pending.delete(id);
        reject(new Error(`CDP ${method} timed out after ${timeoutMs} ms`));
      }, timeoutMs);
      this.pending.set(id, { resolve, reject, timer });
      try {
        this.ws.send(JSON.stringify({ id, method, params }));
      } catch (error) {
        clearTimeout(timer);
        this.pending.delete(id);
        reject(error);
      }
    });
  }

  async evaluate(expression) {
    const result = await this.send('Runtime.evaluate', {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    if (result.exceptionDetails) {
      const exception = result.exceptionDetails.exception;
      const detail = exception?.description ?? exception?.value
        ?? result.exceptionDetails.text;
      throw new Error(detail);
    }
    return result.result.value;
  }

  async screenshot(path) {
    const { data } = await this.send('Page.captureScreenshot', { format: 'png' });
    await writeFile(path, Buffer.from(data, 'base64'));
  }

  async waitForReady() {
    for (let i = 0; i < 100; i++) {
      try {
        if ((await this.evaluate('document.readyState')) === 'complete') return;
      } catch (error) {
        // `Page.reload` resolves before the old execution context is gone; the
        // first probe can still land there. Only that short race is retried.
        const navigating = /Inspected target navigated or closed|Execution context was destroyed/i
          .test(String(error?.message ?? error));
        if (!navigating) throw error;
      }
      await new Promise((r) => setTimeout(r, 100));
    }
    throw new Error('page did not become ready');
  }

  async close() {
    try {
      this.ws.close();
    } catch {
      // Already closed.
    }
    // /json/new creates a real tab; closing only the socket would leave it
    // behind until the browser exits and pile up tabs across scenarios.
    if (!this.targetId) return;
    try {
      await fetch(`${this.cdpBase}/json/close/${encodeURIComponent(this.targetId)}`, {
        signal: AbortSignal.timeout(5000),
      });
    } catch {
      // Browser already exiting; nothing left to clean up.
    }
  }
}
