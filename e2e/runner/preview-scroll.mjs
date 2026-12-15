// E2E scenario: the normalization preview mirrors scrolling by relative
// position, including two wheel events in one frame and a late echo.
import assert from 'node:assert/strict';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

import { defaultArtifactsRoot, env, OFFLINE_CHANNEL_BASE, port, ROOT } from './config.mjs';
import { dismissFirstRunPrompt, finishScenario, openScenario, step } from './harness.mjs';
import { ensureAppBinary, resetDataDir, Services } from './services.mjs';

const ADD_LABEL = 'Добавить';
const SYNC_LABEL = 'Синхронный скроллинг';

const NAME = 'preview-scroll';
const VITE_PORT = port('E2E_VITE_PORT', 1432);
const CDP_PORT = port('E2E_CDP_PORT', 9226);
const BRIDGE_PORT = port('E2E_BRIDGE_PORT', 17894);
const DISPLAY = env('E2E_DISPLAY', ':104');
const SCRATCH = path.join(ROOT, 'tmp', 'e2e', NAME);
const DATA_DIR = path.resolve(env('E2E_DATA_DIR', path.join(SCRATCH, 'data')));

/** Long technical text: normalization rewrites API terms, so pane ranges differ. */
export function buildLongText(lines = 48) {
  const row = (n) =>
    `Блок ${n}: вызови getUserData() через API, проверь https://example.org/docs?id=${n} ` +
    `и прочитай ответ JSON. Функция fetchData(${n}) вернёт статус 200, ` +
    `затем updateConfig() сохранит результат в build/${n}/output.txt.\n`;
  return Array.from({ length: lines }, (_, index) => row(index + 1)).join('').trim();
}

/** Read layout and scroll state of both preview panes in the page. */
export const PANE_METRICS = `(() => {
  const panes = Array.from(document.querySelectorAll('pre'));
  if (panes.length !== 2) throw new Error('expected two preview panes, got ' + panes.length);
  const metric = (el, side) => {
    const rect = el.getBoundingClientRect();
    const range = el.scrollHeight - el.clientHeight;
    return {
      side,
      scrollTop: Math.round(el.scrollTop * 100) / 100,
      scrollHeight: el.scrollHeight,
      clientHeight: el.clientHeight,
      range,
      ratio: range > 0 ? el.scrollTop / range : 0,
      centerX: Math.round(rect.left + rect.width / 2),
      centerY: Math.round(rect.top + rect.height / 2),
      width: Math.round(rect.width),
      height: Math.round(rect.height),
      chars: (el.textContent || '').length,
    };
  };
  return { left: metric(panes[0], 'left'), right: metric(panes[1], 'right') };
})()`;

export function relativePosition(pane) {
  assert.ok(pane.range > 0, 'pane must overflow to have a relative position');
  return pane.scrollTop / pane.range;
}

/** The receiver must sit at the sender's relative position, within rounding. */
export function assertMirrored(source, target, label) {
  assert.ok(source.range > 0 && target.range > 0, `${label}: both panes must overflow`);
  const expected = relativePosition(source) * target.range;
  const tolerance = Math.max(4, target.range * 0.002);
  const error = Math.abs(target.scrollTop - expected);
  assert.ok(
    error <= tolerance,
    `${label}: target scrollTop ${target.scrollTop} != ${expected.toFixed(1)} ` +
      `(error ${error.toFixed(1)} > ${tolerance.toFixed(1)})`,
  );
  return {
    sourceRatio: relativePosition(source),
    targetRatio: relativePosition(target),
    expected: Math.round(expected * 100) / 100,
    error: Math.round(error * 100) / 100,
    tolerance: Math.round(tolerance * 100) / 100,
  };
}

async function waitForStable(cdp, timeoutMs = 5000) {
  await cdp.evaluate(`(async () => {
    const deadline = Date.now() + ${timeoutMs};
    let previous = null;
    let stable = 0;
    while (Date.now() < deadline) {
      const current = Array.from(document.querySelectorAll('pre'))
        .map((el) => el.scrollTop)
        .join(',');
      if (current === previous) {
        stable += 1;
        if (stable >= 3) return true;
      } else {
        stable = 0;
        previous = current;
      }
      await new Promise((resolve) => setTimeout(resolve, 60));
    }
    throw new Error('scroll did not settle');
  })()`);
}

async function wheel(cdp, x, y, deltaY) {
  await cdp.send('Input.dispatchMouseEvent', {
    type: 'mouseMoved',
    x,
    y,
    button: 'none',
    buttons: 0,
  });
  await cdp.send('Input.dispatchMouseEvent', {
    type: 'mouseWheel',
    x,
    y,
    deltaX: 0,
    deltaY,
  });
}

async function runScenario() {
  process.env.E2E_APP_URL ??= `http://127.0.0.1:${VITE_PORT}`;
  process.env.E2E_CDP_URL ??= `http://127.0.0.1:${CDP_PORT}`;
  process.env.E2E_BRIDGE_URL ??= `http://127.0.0.1:${BRIDGE_PORT}`;
  process.env.E2E_ARTIFACTS = env('E2E_ARTIFACTS', path.resolve(defaultArtifactsRoot()));

  const services = new Services({ name: NAME, scratch: SCRATCH });
  services.installSignalCleanup();
  let state;
  try {
    await resetDataDir(DATA_DIR);
    await services.startXvfb(DISPLAY);
    await services.startVite(VITE_PORT);
    await services.startChrome({
      cdpPort: CDP_PORT,
      profileDir: path.join(SCRATCH, 'chrome-profile'),
    });
    const binary = await ensureAppBinary();
    await services.startApp({
      binary,
      bridgePort: BRIDGE_PORT,
      dataDir: DATA_DIR,
      display: DISPLAY,
      channelBase: OFFLINE_CHANNEL_BASE,
    });
    state = await openScenario('preview-scroll', {
      title: 'Предпросмотр: синхронная прокрутка',
      description:
        'Панель нормализации зеркалит прокрутку исходника по относительной позиции, выдерживает два wheel-события в одном кадре и не сбивается от позднего эха.',
    });

    await step(
      state,
      'app-loaded',
      'Приложение загружено; проверяем заголовок и корневой узел.',
      async (cdp) => {
        const shell = await cdp.evaluate(`(() => ({
          title: document.title,
          rootChildren: document.getElementById('root')?.childElementCount ?? 0,
        }))()`);
        assert.equal(shell.title, 'RuVox');
        assert.ok(shell.rootChildren > 0, 'app shell did not render');
        return shell;
      },
    );

    await step(
      state,
      'prompt-dismissed',
      'Свежий профиль показывает предложение загрузить движок; закрываем его, иначе оно блокирует прокрутку колесом.',
      async (cdp) => {
        const dismissed = await dismissFirstRunPrompt(cdp, { timeoutMs: 8000 });
        return { dismissed };
      },
    );

    await step(
      state,
      'preview-opened',
      'Кладём длинный технический текст в E2E-буфер и нажимаем «Добавить»; ждём окно предпросмотра с двумя панелями.',
      async (cdp) => {
        const text = buildLongText();
        await cdp.evaluate(`(() => {
          window.__E2E_CLIPBOARD_TEXT__ = ${JSON.stringify(text)};
          const add = Array.from(document.querySelectorAll('button')).find(
            (el) => (el.textContent || '').trim() === ${JSON.stringify(ADD_LABEL)},
          );
          if (!add) throw new Error('Add button not found');
          add.click();
          return true;
        })()`);
        await cdp.evaluate(`(async () => {
          const deadline = Date.now() + 15000;
          while (Date.now() < deadline) {
            const panes = Array.from(document.querySelectorAll('pre'));
            if (panes.length === 2 && (panes[1].textContent || '').trim().length > 100) return true;
            await new Promise((resolve) => setTimeout(resolve, 50));
          }
          throw new Error('normalization preview did not open');
        })()`);

        const metrics = await cdp.evaluate(PANE_METRICS);
        assert.ok(metrics.left.chars >= text.length, 'left pane lost source text');
        assert.ok(metrics.right.chars > 100, 'right pane has no normalized text');
        assert.ok(metrics.left.range > 100 && metrics.right.range > 100, 'panes do not overflow');
        return { sourceChars: text.length, left: metrics.left, right: metrics.right };
      },
    );

    await step(
      state,
      'before-scroll',
      'Проверяем, что обе панели изначально находятся в начале и переполнены.',
      async (cdp) => {
        const metrics = await cdp.evaluate(PANE_METRICS);
        assert.equal(metrics.left.scrollTop, 0);
        assert.equal(metrics.right.scrollTop, 0);
        return metrics;
      },
    );

    await step(
      state,
      'left-scrolled-before-sync',
      'Прокручиваем левую панель до включения синхронного скроллинга; правая должна остаться на месте.',
      async (cdp) => {
        const before = await cdp.evaluate(PANE_METRICS);
        await wheel(cdp, before.left.centerX, before.left.centerY, 300);
        await waitForStable(cdp);
        const after = await cdp.evaluate(PANE_METRICS);
        assert.ok(after.left.scrollTop > before.left.scrollTop + 10, 'left pane did not scroll');
        assert.equal(after.right.scrollTop, 0);
        return { before, after };
      },
    );

    await step(
      state,
      'sync-enabled',
      'Включаем чекбокс «Синхронный скроллинг»; правая панель должна сразу встать на позицию левой.',
      async (cdp) => {
        const checked = await cdp.evaluate(`(() => {
          const label = Array.from(document.querySelectorAll('label')).find((el) =>
            (el.textContent || '').includes(${JSON.stringify(SYNC_LABEL)}),
          );
          if (!label) throw new Error('sync checkbox not found');
          const input = document.getElementById(label.htmlFor);
          if (!(input instanceof HTMLInputElement) || input.type !== 'checkbox') {
            throw new Error('sync checkbox input not found');
          }
          input.click();
          return input.checked;
        })()`);
        assert.equal(checked, true, 'synchronized scrolling was not enabled');
        await waitForStable(cdp);
        const after = await cdp.evaluate(PANE_METRICS);
        const mirror = assertMirrored(after.left, after.right, 'sync-enabled');
        return { checked, after, mirror };
      },
    );

    await step(
      state,
      'wheel-left',
      'Прокручиваем левую панель колесом и проверяем, что правая встала на ту же относительную позицию.',
      async (cdp) => {
        const before = await cdp.evaluate(PANE_METRICS);
        await wheel(cdp, before.left.centerX, before.left.centerY, 300);
        await waitForStable(cdp);
        const after = await cdp.evaluate(PANE_METRICS);
        assert.ok(after.left.scrollTop > before.left.scrollTop + 10, 'left pane did not scroll');
        const mirror = assertMirrored(after.left, after.right, 'wheel-left');
        return { before, after, mirror };
      },
    );

    await step(
      state,
      'wheel-same-frame',
      'Отправляем два wheel-события подряд в одном кадре; оба должны примениться, а правая панель — синхронизироваться.',
      async (cdp) => {
        const before = await cdp.evaluate(PANE_METRICS);
        // Both wheel events are sent back-to-back in one JS turn; the exact
        // frame boundary is browser-controlled, so assert that both took effect
        // instead of relying on the timing of a ping-pong guard.
        await Promise.all([
          wheel(cdp, before.left.centerX, before.left.centerY, 220),
          wheel(cdp, before.left.centerX, before.left.centerY, 220),
        ]);
        await waitForStable(cdp);
        const after = await cdp.evaluate(PANE_METRICS);
        const delta = after.left.scrollTop - before.left.scrollTop;
        assert.ok(
          delta >= 350,
          `both wheel events must apply: scrolled ${delta.toFixed(1)} px; one 220px event yields ~220`,
        );
        const mirror = assertMirrored(after.left, after.right, 'wheel-same-frame');
        return { before, after, mirror };
      },
    );

    await step(
      state,
      'late-echo-resync',
      'Двигаем правую панель программно и проверяем, что левая догоняет её по относительной позиции: позднее эхо не должно мешать настоящему скроллу.',
      async (cdp) => {
        const before = await cdp.evaluate(PANE_METRICS);
        await cdp.evaluate(`(async () => {
          const right = Array.from(document.querySelectorAll('pre'))[1];
          right.scrollTop = Math.round((right.scrollHeight - right.clientHeight) * 0.25);
          right.dispatchEvent(new Event('scroll'));
          await new Promise((resolve) => setTimeout(resolve, 120));
          return true;
        })()`);
        await waitForStable(cdp);
        const after = await cdp.evaluate(PANE_METRICS);
        assert.ok(Math.abs(after.right.ratio - 0.25) < 0.02, 'receiver did not move');
        const mirror = assertMirrored(after.right, after.left, 'late-echo-resync');
        return { before, after, mirror };
      },
    );

    await step(
      state,
      'late-echo-ignored',
      'Повторно шлём scroll на правой панели без изменения позиции; левая панель не должна сдвинуться.',
      async (cdp) => {
        const before = await cdp.evaluate(PANE_METRICS);
        await cdp.evaluate(`(async () => {
          const right = Array.from(document.querySelectorAll('pre'))[1];
          right.dispatchEvent(new Event('scroll'));
          await new Promise((resolve) => setTimeout(resolve, 120));
          return true;
        })()`);
        await waitForStable(cdp);
        const after = await cdp.evaluate(PANE_METRICS);
        assert.ok(
          Math.abs(after.left.scrollTop - before.left.scrollTop) <= 1,
          'late echo drifted the other pane',
        );
        return { before, after };
      },
    );

    const manifest = await finishScenario(state);
    console.log(JSON.stringify({
      scenario: manifest.scenario,
      result: manifest.result,
      steps: manifest.steps.length,
    }));
    if (manifest.result !== 'pass') process.exitCode = 1;
  } catch (error) {
    if (state) await finishScenario(state, error);
    throw error;
  } finally {
    await services.stop();
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    await runScenario();
  } catch (error) {
    console.error(error);
    process.exitCode = 1;
  }
}
