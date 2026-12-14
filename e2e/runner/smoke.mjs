// Minimal S1 smoke: proves Chrome drives the real backend through the bridge.
import { finishScenario, openScenario, step } from './harness.mjs';

const state = await openScenario('smoke-bridge');

try {
  await step(state, 'app-loaded', async (cdp) => {
    const shell = await cdp.evaluate(`(() => ({
      title: document.title,
      rootChildren: document.getElementById('root')?.childElementCount ?? 0,
      chars: document.body.innerText.length,
    }))()`);
    // The product name lives in <title>, not in the rendered UI text.
    if (shell.title !== 'RuVox' || shell.rootChildren === 0 || shell.chars === 0) {
      throw new Error('app shell did not render');
    }
    return { title: shell.title, chars: shell.chars };
  });

  await step(state, 'real-get-config', async (cdp) => {
    const config = await cdp.evaluate(
      "window.__TAURI_INTERNALS__.invoke('get_config')",
    );
    if (!config || typeof config.engine !== 'string') {
      throw new Error('bridge did not return a real UIConfig');
    }
    return { engine: config.engine };
  });

  await step(state, 'layout-metrics', async () => {
    const metrics = state.manifest.steps.at(-1)?.metrics;
    if (!metrics) throw new Error('layout metrics missing');
    return { overlaps: metrics.overlaps.length };
  });

  const manifest = await finishScenario(state);
  console.log(JSON.stringify({ result: manifest.result, steps: manifest.steps.length }));
  if (manifest.result !== 'pass') process.exitCode = 1;
} catch (error) {
  await finishScenario(state);
  console.error(error);
  process.exitCode = 1;
}
