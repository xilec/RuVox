// One polling primitive for the whole runner. Every wait has an explicit
// timeout and reports the last value/error it saw instead of hanging.
export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

export async function waitUntil(label, check, { timeoutMs = 60_000, intervalMs = 200 } = {}) {
  const deadline = Date.now() + timeoutMs;
  let lastError = null;
  let lastValue;
  for (;;) {
    try {
      const value = await check();
      lastValue = value;
      if (value) return value;
    } catch (error) {
      lastError = error;
    }
    if (Date.now() >= deadline) break;
    await sleep(intervalMs);
  }
  const suffix = lastError ? `: ${lastError.message}` : '';
  throw new Error(
    `${label} timed out after ${timeoutMs} ms (last=${JSON.stringify(lastValue)})${suffix}`,
  );
}

/** Wait for a page-side expression to become truthy. */
export function waitFor(cdp, expression, label, options = {}) {
  const { timeoutMs = 10_000, intervalMs = 100 } =
    typeof options === 'number' ? { timeoutMs: options } : options;
  return waitUntil(label, () => cdp.evaluate(expression), { timeoutMs, intervalMs });
}

/** Wait for an HTTP endpoint to answer with a successful status. */
export function waitForService(label, url, { timeoutMs = 60_000, intervalMs = 200, init } = {}) {
  return waitUntil(
    label,
    async () => {
      try {
        return (await fetch(url, { ...init, signal: AbortSignal.timeout(5_000) })).ok;
      } catch {
        return false;
      }
    },
    { timeoutMs, intervalMs },
  );
}
