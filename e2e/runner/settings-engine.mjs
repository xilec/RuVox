// S3: Settings → «Движок и голос» with unavailable engines from the local channel.
// The real backend answers through the test bridge; no bundle is downloaded.
import { finishScenario, openScenario, step } from './harness.mjs';

const ENGINE_LABELS = {
  silero_native: 'Silero (нативный)',
  silero: 'Silero (Python)',
  teratts: 'TeraTTSv2',
  gigaedge: 'GigaEdge',
};

const ACCENT_PATTERN = /^Акцентуация: (нейросеть|словарь|не удалось проверить|проверяю…)$/;

const state = await openScenario('settings-engine');

function waitFor(cdp, expression, label, timeoutMs = 8000) {
  return cdp.evaluate(`new Promise((resolve, reject) => {
    const deadline = Date.now() + ${timeoutMs};
    const check = () => {
      let value;
      try { value = (${expression}); } catch (error) { reject(error); return; }
      if (value) { resolve(value); return; }
      if (Date.now() >= deadline) {
        reject(new Error(${JSON.stringify(`timeout: ${label}`)}));
        return;
      }
      setTimeout(check, 100);
    };
    check();
  })`);
}

async function closeEngineDropdown(cdp) {
  await cdp.evaluate(`(() => {
    const input = document.querySelector('[data-settings-field="engine"] input:not([type=hidden])');
    input?.focus();
  })()`);
  await cdp.send('Input.dispatchKeyEvent', {
    type: 'keyDown', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27,
  });
  await cdp.send('Input.dispatchKeyEvent', {
    type: 'keyUp', key: 'Escape', code: 'Escape', windowsVirtualKeyCode: 27,
  });
  await waitFor(
    cdp,
    "(() => { const input = document.querySelector('[data-settings-field=\"engine\"] input:not([type=hidden])'); return input?.getAttribute('data-expanded') !== 'true' ? true : null; })()",
    'engine dropdown closed',
  );
}

try {
  await step(state, 'app-loaded', async (cdp) => {
    await waitFor(
      cdp,
      "document.querySelector('[aria-label=\"Открыть настройки\"]') ? true : null",
      'settings entry point',
    );
    const config = await cdp.evaluate(
      "window.__TAURI_INTERNALS__.invoke('get_config')",
    );
    if (!config || typeof config.engine !== 'string') {
      throw new Error('bridge did not return a real UIConfig');
    }
    return { engine: config.engine };
  });

  // A fresh data root raises the first-run bundle prompt; dismiss it so its
  // download button cannot be mistaken for an inline Settings control.
  await step(state, 'prompt-dismissed', async (cdp) => {
    const dialogs = "[...document.querySelectorAll('[role=\"dialog\"]')]";
    const prompt = `${dialogs}.find((d) => d.textContent.includes('Движок по умолчанию') || d.textContent.includes('Скачать движок Silero'))`;
    const dismissed = await cdp.evaluate(`(() => {
      const root = ${prompt};
      if (!root) return false;
      const close = root.querySelector('button.mantine-Modal-close')
        ?? root.querySelector('button[aria-label="Close"]')
        ?? root.querySelector('button[aria-label="Закрыть"]');
      if (!close) throw new Error('first-run prompt has no close control');
      close.click();
      return true;
    })()`);
    if (dismissed) {
      await waitFor(cdp, `!(${prompt}) ? true : null`, 'first-run prompt closed');
    }
    return { dismissed };
  });

  await step(state, 'settings-open', async (cdp) => {
    await cdp.evaluate(`(() => {
      const button = document.querySelector('[aria-label="Открыть настройки"]');
      if (!button) throw new Error('settings entry point missing');
      button.click();
    })()`);
    await waitFor(
      cdp,
      "document.querySelector('[data-settings-field=\"models\"]') && document.body.innerText.includes('Движок и голос') ? true : null",
      'settings engine section',
    );
    return { section: 'Движок и голос' };
  });

  await step(state, 'engine-options', async (cdp) => {
    const availability = await cdp.evaluate(
      "window.__TAURI_INTERNALS__.invoke('get_available_engines')",
    );
    const disabled = Object.entries(availability)
      .filter(([, state]) => !state.available)
      .map(([engine]) => ENGINE_LABELS[engine]);
    if (disabled.length === 0) {
      throw new Error('fixture left every engine available');
    }

    await cdp.evaluate(`(() => {
      const input = document.querySelector('[data-settings-field="engine"] input:not([type=hidden])');
      if (!input) throw new Error('engine selector missing');
      input.click();
    })()`);
    await waitFor(
      cdp,
      "(() => { const input = document.querySelector('[data-settings-field=\"engine\"] input:not([type=hidden])'); const list = document.getElementById(input?.getAttribute('aria-controls') || ''); return list && list.querySelectorAll('[role=\"option\"]').length === 4 ? true : null; })()",
      'engine options',
    );
    const options = await cdp.evaluate(`(() => {
      const input = document.querySelector('[data-settings-field="engine"] input:not([type=hidden])');
      const list = document.getElementById(input.getAttribute('aria-controls'));
      return [...list.querySelectorAll('[role="option"]')].map((el) => ({
        label: el.textContent.trim(),
        disabled: el.getAttribute('data-combobox-disabled') === 'true'
          || el.getAttribute('aria-disabled') === 'true',
      }));
    })()`);
    for (const label of Object.values(ENGINE_LABELS)) {
      const option = options.find((item) => item.label === label);
      if (!option) throw new Error(`engine option missing: ${label}`);
      const expected = disabled.includes(label);
      if (option.disabled !== expected) {
        throw new Error(`${label}: disabled=${option.disabled}, expected ${expected}`);
      }
    }
    await closeEngineDropdown(cdp);

    return { disabled, options: options.length, available: Object.keys(availability).length - disabled.length };
  });

  await step(state, 'no-inline-downloads', async (cdp) => {
    const found = await cdp.evaluate(`(() => {
      const dialog = [...document.querySelectorAll('[role="dialog"]')]
        .find((d) => d.textContent.includes('Движок и голос'));
      if (!dialog) throw new Error('settings dialog missing');
      const captions = [
        'Бандл моделей GigaEdge не скачан',
        'Бандл моделей TeraTTS не скачан',
      ];
      return {
        controls: dialog.querySelectorAll('[data-bundle-download], [data-bundle-progress]').length,
        captions: captions.filter((text) => dialog.textContent.includes(text)),
        buttons: [...dialog.querySelectorAll('button')]
          .map((b) => b.textContent.trim())
          .filter((text) => text.startsWith('Скачать')),
      };
    })()`);
    if (found.controls || found.captions.length || found.buttons.length) {
      throw new Error(`inline download UI: ${JSON.stringify(found)}`);
    }
    return found;
  });

  await step(state, 'models-entry', async (cdp) => {
    const models = await cdp.evaluate(`(() => {
      const row = document.querySelector('[data-settings-field="models"]');
      if (!row) throw new Error('models row missing');
      const buttons = [...row.querySelectorAll('button')]
        .filter((b) => b.textContent.trim() === 'Открыть');
      return { count: buttons.length, enabled: buttons[0]?.disabled === false };
    })()`);
    if (models.count !== 1 || !models.enabled) {
      throw new Error(`models entry point unavailable: ${JSON.stringify(models)}`);
    }
    return models;
  });

  await step(state, 'accent-status', async (cdp) => {
    const accent = await cdp.evaluate(`(() => {
      const row = document.querySelector('[data-settings-field="accent"]');
      if (!row) throw new Error('accent row missing');
      const text = (row.textContent || '').replace(/\\s+/g, ' ').trim();
      const span = row.querySelector('[data-accent-mode]');
      const lineHeight = parseFloat(getComputedStyle(span).lineHeight) || 20;
      const box = row.getBoundingClientRect();
      return { text, lines: Math.round(box.height / lineHeight), height: Math.round(box.height) };
    })()`);
    if (!ACCENT_PATTERN.test(accent.text) || accent.lines !== 1) {
      throw new Error(`accent status is not one line: ${JSON.stringify(accent)}`);
    }
    return accent;
  });

  await step(state, 'layout-metrics', async () => {
    const metrics = state.manifest.steps.at(-1)?.metrics;
    if (!metrics) throw new Error('layout metrics missing');
    if (metrics.overlaps.length) {
      throw new Error(`DOM overlaps: ${JSON.stringify(metrics.overlaps)}`);
    }
    return { boxes: metrics.boxes.length, overlaps: 0 };
  });

  const manifest = await finishScenario(state);
  console.log(JSON.stringify({ result: manifest.result, steps: manifest.steps.length }));
  if (manifest.result !== 'pass') process.exitCode = 1;
} catch (error) {
  await finishScenario(state);
  console.error(error);
  process.exitCode = 1;
}
