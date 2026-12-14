// Minimal CDP client for the E2E runner. Node 24 provides global WebSocket.
// Only the commands the runner uses are wrapped; no external dependency.
import { writeFile } from 'node:fs/promises';

export class Cdp {
  constructor(ws, { cdpBase = '', targetId = null } = {}) {
    this.ws = ws;
    this.cdpBase = cdpBase;
    this.targetId = targetId;
    this.nextId = 1;
    this.pending = new Map();
    this.events = [];
    ws.addEventListener('message', (event) => {
      const message = JSON.parse(event.data);
      if (message.id && this.pending.has(message.id)) {
        const { resolve, reject } = this.pending.get(message.id);
        this.pending.delete(message.id);
        if (message.error) reject(new Error(JSON.stringify(message.error)));
        else resolve(message.result);
      } else if (message.method) {
        this.events.push(message);
      }
    });
  }

  static async attach(cdpBase, url) {
    const target = await fetch(
      `${cdpBase}/json/new?${encodeURIComponent(url)}`,
      { method: 'PUT' },
    ).then((r) => r.json());
    const ws = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
      ws.addEventListener('open', resolve, { once: true });
      ws.addEventListener('error', reject, { once: true });
    });
    return new Cdp(ws, { cdpBase, targetId: target.id });
  }

  send(method, params = {}) {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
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
      if ((await this.evaluate('document.readyState')) === 'complete') return;
      await new Promise((r) => setTimeout(r, 100));
    }
    throw new Error('page did not become ready');
  }

  async close() {
    this.ws.close();
    // /json/new creates a real tab; closing only the socket would leave it
    // behind until the browser exits and pile up tabs across scenarios.
    if (!this.targetId) return;
    await fetch(
      `${this.cdpBase}/json/close/${encodeURIComponent(this.targetId)}`,
    );
  }
}
