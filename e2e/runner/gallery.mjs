// Builds the pre-release review artifacts from E2E manifests:
// - index.html: human gallery (scenario title/description, ordered steps,
//   screenshots and step captions);
// - llm.md: compact Markdown index for an LLM reviewer with the same
//   metadata and relative screenshot paths.
// Both are regenerated from manifests, so adding/removing/renaming a scenario
// or a step updates the pages on the next gallery run.
import { createHash } from 'node:crypto';
import { readdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

import { defaultArtifactsRoot, env } from './config.mjs';

function escapeHtml(value) {
  return String(value).replace(/[&<>"']/g, (ch) => ({
    '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
  })[ch]);
}

function escapeMarkdown(value) {
  return String(value).replace(/\|/g, '\\|').replace(/\n/g, ' ');
}

async function validateScenario(dir, manifest, relDir) {
  const problems = [];
  if (!manifest.title) problems.push(`${relDir}: manifest.title is missing`);
  if (!manifest.description) problems.push(`${relDir}: manifest.description is missing`);
  if (!Array.isArray(manifest.steps)) {
    problems.push(`${relDir}: manifest.steps is missing`);
  } else if (manifest.steps.length === 0 && (manifest.result !== 'fail' || !manifest.error)) {
    problems.push(`${relDir}: manifest.steps is empty for a non-failed scenario`);
  }
  for (const step of Array.isArray(manifest.steps) ? manifest.steps : []) {
    const label = `${relDir}/${step.name ?? '?'}`;
    if (!step.description) problems.push(`${label}: step description is missing`);
    if (!step.screenshot || path.basename(step.screenshot) !== step.screenshot) {
      problems.push(`${label}: screenshot must be a plain file name`);
      continue;
    }
    let bytes;
    try {
      bytes = await readFile(path.join(dir, step.screenshot));
    } catch (error) {
      problems.push(`${label}: screenshot ${step.screenshot} is unreadable (${error.message})`);
      continue;
    }
    if (!step.sha256) {
      problems.push(`${label}: manifest sha256 is missing`);
    } else {
      const actual = createHash('sha256').update(bytes).digest('hex');
      if (actual !== step.sha256) {
        problems.push(
          `${label}: screenshot sha256 mismatch (manifest ${step.sha256}, file ${actual})`,
        );
      }
    }
  }
  return problems;
}

async function findManifests(root) {
  const found = [];
  const walk = async (dir, depth) => {
    const entries = await readdir(dir, { withFileTypes: true });
    for (const entry of entries.sort((a, b) => a.name.localeCompare(b.name))) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory() && depth < 3) await walk(full, depth + 1);
      if (entry.isFile() && entry.name === 'manifest.json') {
        found.push({ dir, manifestPath: full });
      }
    }
  };
  await walk(root, 0);
  const scenarios = [];
  const problems = [];
  for (const { dir, manifestPath } of found) {
    try {
      const manifest = JSON.parse(await readFile(manifestPath, 'utf8'));
      const relDir = path.relative(root, dir).split(path.sep).join('/');
      scenarios.push({ dir, relDir, manifest });
      problems.push(...await validateScenario(dir, manifest, relDir));
    } catch (error) {
      problems.push(`${path.relative(root, manifestPath)}: ${error.message}`);
    }
  }
  if (problems.length > 0) {
    throw new Error(`gallery validation failed:\n- ${problems.join('\n- ')}`);
  }
  return scenarios.sort((a, b) =>
    (a.manifest.started_at ?? '').localeCompare(b.manifest.started_at ?? '')
    || a.relDir.localeCompare(b.relDir));
}

function stepDetail(step) {
  if (step.detail === null || step.detail === undefined) return '';
  const json = JSON.stringify(step.detail);
  return json.length > 600 ? `${json.slice(0, 600)}…` : json;
}

function renderHtml(scenarios) {
  const passed = scenarios.filter((s) => s.manifest.result === 'pass').length;
  const sections = scenarios.map(({ relDir, manifest }, scenarioIndex) => {
    const title = manifest.title || manifest.scenario || relDir;
    const description = manifest.description || '';
    const steps = (manifest.steps ?? []).map((step, index) => {
      const src = `${relDir}/${step.screenshot}`;
      const detail = stepDetail(step);
      const metrics = step.metrics
        ? `<details><summary>DOM-метрики: пересечений ${step.metrics.overlaps?.length ?? 0}, элементов ${step.metrics.boxes?.length ?? 0}</summary><pre>${escapeHtml(JSON.stringify(step.metrics, null, 2))}</pre></details>`
        : '';
      const detailBlock = detail
        ? `<details><summary>Детали шага</summary><pre>${escapeHtml(JSON.stringify(step.detail, null, 2))}</pre></details>`
        : '';
      return `<li class="step ${escapeHtml(step.result)}">
  <h3>${index + 1}. ${escapeHtml(step.name)} <span class="badge">${escapeHtml(step.result)}</span></h3>
  <p class="caption">${escapeHtml(step.description || step.name)}</p>
  <a href="${escapeHtml(src)}"><img src="${escapeHtml(src)}" alt="${escapeHtml(step.description || step.name)}" loading="lazy"></a>
  ${detailBlock}${metrics}
</li>`;
    }).join('\n');
    return `<section id="scenario-${scenarioIndex}">
  <h2>${escapeHtml(title)} <span class="badge">${escapeHtml(manifest.result)}</span></h2>
  <p class="scenario-id">${escapeHtml(manifest.scenario || relDir)}</p>
  ${description ? `<p class="description">${escapeHtml(description)}</p>` : ''}
  ${manifest.error ? `<p class="error">Ошибка сценария: ${escapeHtml(manifest.error)}</p>` : ''}
  <p class="meta">commit ${escapeHtml(manifest.commit ?? 'unknown')} · ${escapeHtml(manifest.started_at ?? '')} · ${escapeHtml(manifest.browser ?? '')} ${escapeHtml(manifest.browser_version ?? '')} · ${escapeHtml(manifest.os ?? '')} · viewport ${manifest.viewport ? `${manifest.viewport.width}×${manifest.viewport.height}` : '—'}</p>
  <ol class="steps">${steps}</ol>
</section>`;
  }).join('\n');
  return `<!doctype html>
<html lang="ru">
<meta charset="utf-8">
<title>RuVox E2E gallery</title>
<style>
body { font: 14px system-ui, sans-serif; margin: 2rem; color: #222; max-width: 1100px; }
img { max-width: 900px; border: 1px solid #ccc; margin: .5rem 0; display: block; }
li.step { margin-bottom: 2rem; }
.badge { font-size: 12px; font-weight: 500; padding: 2px 6px; border-radius: 4px; background: #eee; }
.pass > .badge, .step.ok > h3 .badge { background: #d8f5dc; }
.fail > .badge, .step.error > h3 .badge { background: #ffd8d8; }
section { border-top: 2px solid #ddd; padding-top: 1.5rem; margin-top: 2rem; }
.caption { font-size: 15px; margin: .25rem 0 .75rem; }
.description { font-size: 16px; }
.error { color: #8b0000; }
.meta, .scenario-id { color: #666; font-size: 12px; }
details { margin: .25rem 0; }
pre { white-space: pre-wrap; font-size: 12px; background: #f6f6f6; padding: .5rem; }
</style>
<h1>RuVox E2E gallery</h1>
<p>Сценариев: ${scenarios.length}, passed: ${passed}, failed: ${scenarios.length - passed}. Страница собрана из манифестов прогона; для каждого шага указаны название, описание ситуации/действий и скриншот.</p>
<p><a href="llm.md">Markdown-версия для LLM-ревью</a></p>
${sections || '<p>No artifacts found.</p>'}
</html>
`;
}

function renderMarkdown(scenarios) {
  const lines = [
    '# RuVox E2E review',
    '',
    'Пройди по скриншотам и сверь каждый с описанием шага и деталями (detail/metrics).',
    'Для проверки каждого изображения используй путь из строки `screenshot`;',
    'отмечай расхождения между описанием, detail и тем, что видно на скриншоте.',
    '',
    `Сценариев: ${scenarios.length}; passed: ${scenarios.filter((s) => s.manifest.result === 'pass').length}.`,
    '',
  ];
  for (const { relDir, manifest } of scenarios) {
    const title = manifest.title || manifest.scenario || relDir;
    lines.push(`## ${escapeMarkdown(title)} (${manifest.result})`);
    if (manifest.description) lines.push('', manifest.description);
    if (manifest.error) lines.push('', `Ошибка сценария: ${escapeMarkdown(manifest.error)}`);
    lines.push(
      '',
      `- scenario: \`${manifest.scenario ?? relDir}\``,
      `- commit: ${manifest.commit ?? 'unknown'}`,
      `- started: ${manifest.started_at ?? 'unknown'}`,
      `- browser: ${manifest.browser ?? 'unknown'} ${manifest.browser_version ?? ''}`.trim(),
      `- os: ${manifest.os ?? 'unknown'}`,
      `- viewport: ${manifest.viewport ? `${manifest.viewport.width}x${manifest.viewport.height}` : 'unknown'}`,
      '',
      '| # | step | результат | описание | screenshot |',
      '| --- | --- | --- | --- | --- |',
    );
    for (const step of manifest.steps ?? []) {
      const screenshot = `${relDir}/${step.screenshot}`;
      const description = escapeMarkdown(step.description || '—');
      lines.push(
        `| ${step.index} | ${escapeMarkdown(step.name)} | ${escapeMarkdown(step.result)} | ${description} | \`${screenshot}\` |`,
      );
      const detail = stepDetail(step);
      if (detail) lines.push('', `  detail: \`${escapeMarkdown(detail)}\``);
    }
    lines.push('');
  }
  return `${lines.join('\n')}\n`;
}

export async function renderGallery({ root = env('E2E_ARTIFACTS', defaultArtifactsRoot()) } = {}) {
  await readdir(root); // fail loudly when the artifact root does not exist
  const scenarios = await findManifests(root);
  const html = renderHtml(scenarios);
  const markdown = renderMarkdown(scenarios);
  const htmlPath = path.join(root, 'index.html');
  const markdownPath = path.join(root, 'llm.md');
  await writeFile(htmlPath, html);
  await writeFile(markdownPath, markdown);
  return { root, htmlPath, markdownPath, scenarios: scenarios.length };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const result = await renderGallery();
  console.log(result.htmlPath);
  console.log(result.markdownPath);
}
