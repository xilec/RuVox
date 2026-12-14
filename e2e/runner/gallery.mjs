// Builds a browsable HTML gallery from E2E artifacts for the pre-release report.
import { readdir, readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';

const root = process.env.E2E_ARTIFACTS ?? 'artifacts/e2e/local';
const scenarios = (await readdir(root, { withFileTypes: true }))
  .filter((entry) => entry.isDirectory())
  .map((entry) => entry.name)
  .sort();

const sections = [];
for (const scenario of scenarios) {
  const dir = path.join(root, scenario);
  let manifest;
  try {
    manifest = JSON.parse(await readFile(path.join(dir, 'manifest.json'), 'utf8'));
  } catch {
    continue;
  }
  const steps = manifest.steps
    .map((step) => {
      const detail = step.detail ? ` — ${escapeHtml(JSON.stringify(step.detail))}` : '';
      return `<li><strong>${escapeHtml(step.name)}</strong> (${escapeHtml(step.result)})${detail}<br><img src="${escapeHtml(scenario)}/${escapeHtml(step.screenshot)}" alt="${escapeHtml(step.name)}" loading="lazy"></li>`;
    })
    .join('\n');
  sections.push(
    `<section><h2>${escapeHtml(scenario)} — ${escapeHtml(manifest.result)}</h2><p>commit ${escapeHtml(manifest.commit)} · ${escapeHtml(manifest.started_at)} · ${escapeHtml(manifest.browser)}</p><ol>${steps}</ol></section>`,
  );
}

const html = `<!doctype html>
<meta charset="utf-8">
<title>RuVox E2E gallery</title>
<style>
body { font: 14px system-ui, sans-serif; margin: 2rem; color: #222; }
img { max-width: 720px; border: 1px solid #ccc; margin: .5rem 0; }
li { margin-bottom: 1.5rem; }
section { border-top: 1px solid #ddd; padding-top: 1rem; }
</style>
<h1>RuVox E2E gallery</h1>
${sections.join('\n') || '<p>No artifacts found.</p>'}
`;

await writeFile(path.join(root, 'index.html'), html);
console.log(path.join(root, 'index.html'));

function escapeHtml(value) {
  return String(value).replace(/[&<>"']/g, (ch) => ({
    '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;',
  })[ch]);
}
