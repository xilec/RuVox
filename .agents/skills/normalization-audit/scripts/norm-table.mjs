#!/usr/bin/env node
// Turn the audit's markdown table into an .xlsx for spreadsheet review.
//
//   node norm-table.mjs --md <out>/errors.md [--xlsx <out>/errors.xlsx]
//
// The markdown table is the working format (it is what the report shows when it
// is short). The script renders it as a flat ODS document (`.fods`), which keeps
// per-column widths and cell wrapping under our control, and lets LibreOffice
// export that into a real workbook. The intermediate `.fods` is removed on
// success and kept on failure as a fallback the user can open in any
// spreadsheet editor.
//
// Requires LibreOffice (`soffice`). If it is missing, the script exits with a
// message and leaves the `.fods` next to the markdown.
//
// Markdown contract: one table, pipe cells, no `|` inside a cell (escape it as
// `\|` if it must be there). Bold/links are kept as plain text.

import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const options = {};
const argv = process.argv.slice(2);
for (let i = 0; i < argv.length; i += 1) {
  const arg = argv[i];
  if (!arg.startsWith("--")) fail(`unexpected argument: ${arg}`);
  const key = arg.slice(2);
  const value = argv[i + 1];
  if (value === undefined || value.startsWith("--")) fail(`${arg} needs a value`);
  options[key] = value;
  i += 1;
}

function fail(message) {
  console.error(`norm-table: ${message}`);
  process.exit(2);
}

function escapeXml(value) {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function splitRow(line) {
  const trimmed = line.replace(/^\|/, "").replace(/\|$/, "");
  const cells = [];
  let current = "";
  for (let i = 0; i < trimmed.length; i += 1) {
    const char = trimmed[i];
    if (char === "\\" && trimmed[i + 1] === "|") {
      current += "|";
      i += 1;
      continue;
    }
    if (char === "|") {
      cells.push(current.trim());
      current = "";
      continue;
    }
    current += char;
  }
  cells.push(current.trim());
  return cells;
}

function parseTable(markdown) {
  const lines = markdown
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.startsWith("|"));
  if (lines.length < 2) fail("no markdown table found in the input");

  const isSeparator = (cells) => cells.every((cell) => /^:?-{2,}:?$/.test(cell));
  const rows = lines.map(splitRow).filter((cells) => !isSeparator(cells));
  const width = Math.max(...rows.map((cells) => cells.length));
  return rows.map((cells) => [...cells, ...Array(width - cells.length).fill("")]);
}

// Column widths in HTML px (1 px = 0.0265 cm). The audit table is capped so the
// whole sheet fits a normal window without horizontal scrolling: every column
// has a ceiling and long cells wrap instead of stretching the column. The first
// column only has to hold a row number (up to three digits).
const AUDIT_WIDTHS = [32, 165, 215, 190, 255, 245, 245, 150];
const TOTAL_WIDTH = 1500;
const PX_TO_CM = 0.0264583;

function widthsFor(rows) {
  if (rows[0].length === AUDIT_WIDTHS.length) return AUDIT_WIDTHS;
  const natural = rows[0].map((_, column) => {
    const longest = Math.max(...rows.map((cells) => [...(cells[column] ?? "")].length));
    return Math.min(Math.max(40, longest * 7 + 14), 300);
  });
  const scale = Math.min(1, TOTAL_WIDTH / natural.reduce((sum, width) => sum + width, 0));
  return natural.map((width) => Math.max(40, Math.round(width * scale)));
}

function toFods(rows) {
  const header = rows[0];
  const body = rows.slice(1);
  const widths = widthsFor(rows);

  const columns = widths
    .map(
      (width, index) =>
        `<style:style style:name="co${index + 1}" style:family="table-column">` +
        `<style:table-column-properties style:column-width="${(width * PX_TO_CM).toFixed(2)}cm"/>` +
        `</style:style>`,
    )
    .join("\n  ");

  const cellStyle =
    `<style:style style:name="cell" style:family="table-cell">` +
    `<style:table-cell-properties fo:border="0.5pt solid #bbbbbb" fo:padding="0.05cm" ` +
    `fo:wrap-option="wrap" style:vertical-align="top"/>` +
    `</style:style>`;
  const headStyle =
    `<style:style style:name="head" style:family="table-cell">` +
    `<style:table-cell-properties fo:border="0.5pt solid #bbbbbb" fo:padding="0.05cm" ` +
    `fo:wrap-option="wrap" style:vertical-align="top" fo:background-color="#eeeeee"/>` +
    `<style:text-properties fo:font-weight="bold"/>` +
    `</style:style>`;
  const rowStyle =
    `<style:style style:name="row" style:family="table-row">` +
    `<style:table-row-properties style:use-optimal-row-height="true"/>` +
    `</style:style>`;

  const renderRow = (cells, style) =>
    `<table:table-row table:style-name="row">` +
    cells
      .map(
        (cell) =>
          `<table:table-cell table:style-name="${style}" office:value-type="string">` +
          (cell ? `<text:p>${escapeXml(cell)}</text:p>` : `<text:p/>`) +
          `</table:table-cell>`,
      )
      .join("") +
    `</table:table-row>`;

  return `<?xml version="1.0" encoding="UTF-8"?>
<office:document
  xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
  xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0"
  xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"
  xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0"
  xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0"
  office:mimetype="application/vnd.oasis.opendocument.spreadsheet"
  office:version="1.3">
 <office:automatic-styles>
  ${columns}
  ${cellStyle}
  ${headStyle}
  ${rowStyle}
 </office:automatic-styles>
 <office:body>
  <office:spreadsheet>
   <table:table table:name="Ошибки">
${widths.map((_, index) => `    <table:table-column table:style-name="co${index + 1}"/>`).join("\n")}
${renderRow(header, "head")}
${body.map((cells) => renderRow(cells, "cell")).join("\n")}
   </table:table>
  </office:spreadsheet>
 </office:body>
</office:document>
`;
}

// ── Main ────────────────────────────────────────────────────────────────────

const mdPath = options.md;
if (!mdPath) fail("--md FILE is required");
const mdAbs = path.resolve(mdPath);
if (!fs.existsSync(mdAbs)) fail(`input not found: ${mdAbs}`);

const xlsxAbs = path.resolve(options.xlsx ?? mdAbs.replace(/\.md$/i, "") + ".xlsx");
const xlsxStem = path.basename(xlsxAbs, path.extname(xlsxAbs));
// LibreOffice derives the output name from the input name, so the intermediate
// must not end with `.xlsx`: it would produce `<name>.xlsx.xlsx`.
const fodsAbs = path.join(path.dirname(xlsxAbs), `${xlsxStem}.table.fods`);
const producedAbs = fodsAbs.replace(/\.fods$/, ".xlsx");
const profileAbs = path.join(path.dirname(xlsxAbs), ".lo-profile");

const rows = parseTable(fs.readFileSync(mdAbs, "utf8"));
fs.mkdirSync(path.dirname(xlsxAbs), { recursive: true });
fs.writeFileSync(fodsAbs, toFods(rows));

fs.rmSync(xlsxAbs, { force: true });
const result = spawnSync(
  "soffice",
  [
    "--headless",
    "--norestore",
    `-env:UserInstallation=file://${profileAbs}`,
    "--convert-to",
    "xlsx:Calc MS Excel 2007 XML",
    "--outdir",
    path.dirname(xlsxAbs),
    fodsAbs,
  ],
  { encoding: "utf8", timeout: 180_000 },
);

fs.rmSync(profileAbs, { recursive: true, force: true });

if (result.error || result.status !== 0 || !fs.existsSync(producedAbs)) {
  const reason = result.error?.message ?? result.stderr?.trim().split("\n").pop();
  console.error(
    `norm-table: conversion failed (${reason ?? "unknown error"}); kept ${fodsAbs}`,
  );
  process.exit(1);
}

if (producedAbs !== xlsxAbs) {
  fs.rmSync(xlsxAbs, { force: true });
  fs.renameSync(producedAbs, xlsxAbs);
}
fs.rmSync(fodsAbs, { force: true });
console.log(`${rows.length - 1} rows -> ${xlsxAbs}`);
