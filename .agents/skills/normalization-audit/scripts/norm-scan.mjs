#!/usr/bin/env node
// Helpers for the normalization audit. This script never judges: it produces
// the Silero model input and a list of fragments worth verifying.
//
//   node norm-scan.mjs model-input [--alphabet "…"] < text > model-input.txt
//   node norm-scan.mjs candidates --source F [--narrated F] [--out F.md]
//
// `model-input` mirrors `silero-native/src/frontend/text.rs`: the text is
// sanitized (newlines and space runs collapse), lowercased, dash-mapped and
// filtered to the v5_ru alphabet, which is `symbols[3:]` of the bundle's
// `frontend.json`. It is the input **before** the accentor adds `+` and `ё`.
//
// `candidates` scans the source text for fragments whose current reading is
// suspicious (hashes, slashes, filenames, vowel-less abbreviations) and the
// narrated output for what must not survive it (Latin letters, digits,
// characters outside the alphabet that glue words). Treat every row as a
// question, not as a finding.

import fs from "node:fs";

const DEFAULT_ALPHABET = "!+,-.:;?абвгдежзийклмнопрстуфхцчшщъыьэюяё–… ";

// Dropped characters that carry no sound anyway: reporting them would bury
// the ones that matter ("/", "=", "&", "|").
const SILENT_DROPPED = new Set([
  '"', "'", "«", "»", "(", ")", "[", "]", "{", "}", "<", ">",
]);

const [, , command, ...rest] = process.argv;

function fail(message) {
  console.error(`norm-scan: ${message}`);
  process.exit(2);
}

// ── Arguments ───────────────────────────────────────────────────────────────

function parseOptions(argv) {
  const options = {};
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (!arg.startsWith("--")) fail(`unexpected argument: ${arg}`);
    const value = argv[i + 1];
    if (value === undefined || value.startsWith("--")) {
      fail(`${arg} needs a value`);
    }
    options[arg.slice(2)] = value;
    i += 1;
  }
  return options;
}

// ── Model input ─────────────────────────────────────────────────────────────

function modelText(text, alphabet) {
  const folded = text
    .replace(/\s*\n\s*/g, " ")
    .replace(/ +/g, " ")
    .trim()
    .toLowerCase()
    .replace(/—/g, "–")
    .replace(/‑/g, "-");
  const chars = [...folded];
  let kept = "";
  const dropped = [];
  for (let i = 0; i < chars.length; i += 1) {
    if (alphabet.has(chars[i])) {
      kept += chars[i];
    } else {
      dropped.push({
        char: chars[i],
        prev: chars[i - 1] ?? "",
        next: chars[i + 1] ?? "",
        index: i,
      });
    }
  }
  return { kept, chars, dropped };
}

// ── Candidate scanning ──────────────────────────────────────────────────────

const FILENAME_EXTENSIONS = [
  "rs", "toml", "md", "markdown", "yaml", "yml", "json", "jsonl", "ts", "tsx",
  "js", "mjs", "cjs", "py", "sh", "bash", "lock", "cfg", "ini", "txt", "css",
  "html", "htm", "sql", "go", "kt", "java", "c", "h", "cpp", "hpp", "cs", "rb",
  "php", "xml", "svg", "png", "jpg", "jpeg", "toml",
];

const FILENAME_RE = new RegExp(
  `^[\\p{L}\\p{N}_.-]+\\.(?:${[...new Set(FILENAME_EXTENSIONS)].join("|")})$`,
  "iu",
);
const HASH_RE = /(?<![\p{L}\p{N}_])[0-9a-fA-F]{6,}(?![\p{L}\p{N}_])/gu;
const LATIN_WORD_RE = /[A-Za-z]+/g;
const DIGITS_RE = /\d+/g;
const VOWEL_LESS_ABBREV_RE = /^[a-z]{2,6}$/;

const ROOTED_PREFIXES = ["/", "~", "./", "../"];

/** The token without the punctuation that surrounds it. */
function core(token) {
  return token
    .replace(/^[^\p{L}\p{N}_~.\/-]+/u, "")
    .replace(/[^\p{L}\p{N}_\-.]+$/u, "");
}

function contextOf(text, index, length = 0) {
  const start = Math.max(0, index - 18);
  const end = Math.min(text.length, index + length + 18);
  return text
    .slice(start, end)
    .replace(/\s+/g, " ")
    .trim();
}

function isRooted(token) {
  return ROOTED_PREFIXES.some((prefix) => token.startsWith(prefix));
}

function isUrl(token) {
  return token.includes("://") || /^(?:www\.)/i.test(token);
}

function slashCandidate(token) {
  if (!token.includes("/") || isUrl(token) || isRooted(token)) return false;
  if (/^\d+(?:\/\d+)+$/.test(token)) return false; // 24/7 is read as a fraction
  const first = token.split("/")[0];
  // A dotted or port-bearing first segment is a host; the pipeline reads it
  // as a scheme-less URL, so the slash is already handled.
  if (first.includes(".") || first.includes(":")) return false;
  return true;
}

function scanSource(source) {
  const rows = [];
  const urlSpans = [];
  for (const match of source.matchAll(/\b(?:https?|ftp|ssh|git):\/\/[^\s<>"'()]+/g)) {
    urlSpans.push([match.index, match.index + match[0].length]);
  }
  const inUrlSpan = (index) => urlSpans.some(([a, b]) => index >= a && index < b);

  for (const match of source.matchAll(/\S+/g)) {
    const token = match[0];
    const index = match.index;
    if (inUrlSpan(index)) continue;
    const tokenCore = core(token);
    if (tokenCore.length === 0) continue;

    // Commit hashes and similar digit-letter identifiers.
    for (const hash of tokenCore.matchAll(HASH_RE)) {
      const fragment = hash[0];
      const hasDigit = /\d/.test(fragment);
      const hasLetter = /[a-fA-F]/.test(fragment);
      if (hasDigit && hasLetter) {
        rows.push({
          kind: "хеш/идентификатор",
          fragment,
          context: contextOf(source, index + hash.index),
          note: "читается ли по символам, а не как число или «градусы»?",
        });
      } else if (hasLetter) {
        rows.push({
          kind: "hex-слово",
          fragment,
          context: contextOf(source, index + hash.index),
          note: "hex-слово: не читается ли оно как английское слово?",
        });
      }
    }

    // Slash between words: the pipeline leaves it, Silero drops it silently.
    if (slashCandidate(tokenCore)) {
      rows.push({
        kind: "слэш",
        fragment: tokenCore,
        context: contextOf(source, index),
        note: "«/» остаётся в тексте и выпадает у Silero — слова склеиваются",
      });
    }

    // Bare filenames (rooted paths are handled by the pipeline).
    const lastSegment = (tokenCore.split("/").pop() ?? tokenCore).replace(/\.+$/, "");
    if (!isRooted(tokenCore) && FILENAME_RE.test(lastSegment)) {
      rows.push({
        kind: "имя файла",
        fragment: lastSegment,
        context: contextOf(source, index),
        note: "точка перед расширением не озвучивается; поведение закреплено тестом",
      });
    }

    // Vowel-less lowercase abbreviations read as if they were words.
    if (
      VOWEL_LESS_ABBREV_RE.test(tokenCore) &&
      !/[aeiouy]/.test(tokenCore) &&
      !FILENAME_RE.test(lastSegment)
    ) {
      rows.push({
        kind: "аббревиатура",
        fragment: tokenCore,
        context: contextOf(source, index),
        note: "нет гласных: читается ли по буквам, а не как слово?",
      });
    }
  }

  // A hyphen torn off by a space is a source typo ("Tauri- IPC").
  for (const match of source.matchAll(/[\p{L}\p{N}]+-\s/gu)) {
    rows.push({
      kind: "дефис и пробел",
      fragment: match[0].trim(),
      context: contextOf(source, match.index),
      note: "опечатка в исходнике: дефис отделён пробелом",
    });
  }

  return rows;
}

function scanNarrated(narrated, alphabet) {
  const rows = [];

  for (const match of narrated.matchAll(LATIN_WORD_RE)) {
    rows.push({
      kind: "латиница осталась",
      fragment: match[0],
      context: contextOf(narrated, match.index, match[0].length),
      note: "на озвучивающем маршруте латиница должна быть переложена кириллицей",
    });
  }

  for (const match of narrated.matchAll(DIGITS_RE)) {
    rows.push({
      kind: "цифры остались",
      fragment: match[0],
      context: contextOf(narrated, match.index),
      note: "профиль с Digits::Expanded не должен оставлять цифры",
    });
  }

  for (const dropped of modelText(narrated, alphabet).dropped) {
    if (dropped.char === "\n" || SILENT_DROPPED.has(dropped.char)) continue;
    const glues =
      /[\p{L}\p{N}]/u.test(dropped.prev) && /[\p{L}\p{N}]/u.test(dropped.next);
    rows.push({
      kind: glues ? "выпадает и склеивает" : "вне алфавита",
      fragment: dropped.char,
      context: contextOf(narrated, dropped.index),
      note: glues
        ? "символ исчезнет между буквами — слова сольются в одно"
        : "символ не дойдёт до модели; звука нет",
    });
  }

  return rows;
}

/** One row per (kind, fragment); repeats only bump the count. */
function dedupe(rows) {
  const unique = new Map();
  for (const row of rows) {
    const key = `${row.kind}\u0000${row.fragment}`;
    const seen = unique.get(key);
    if (seen) {
      seen.count += 1;
      continue;
    }
    unique.set(key, { ...row, count: 1 });
  }
  return [...unique.values()];
}

// ── Output ──────────────────────────────────────────────────────────────────

function escapeCell(value) {
  return String(value).replace(/\|/g, "\\|").replace(/`/g, "'").replace(/\n/g, " ");
}

function render(rows) {
  if (rows.length === 0) {
    return "# Кандидаты\n\nНичего подозрительного: кандидатов нет.\n";
  }
  const counts = new Map();
  for (const row of rows) counts.set(row.kind, (counts.get(row.kind) ?? 0) + 1);
  const summary = [...counts.entries()]
    .map(([kind, count]) => `${kind}: ${count}`)
    .join(", ");

  const lines = [
    "# Кандидаты",
    "",
    `Найдено ${rows.length} (${summary}). Это не приговор: каждую строку надо`,
    "проверить прогоном фрагмента через пайплайн, прежде чем она станет ошибкой.",
    "",
    "| # | Вид | Фрагмент | Контекст | Что проверить |",
    "|---|---|---|---|---|",
  ];
  rows.forEach((row, index) => {
    const repeated = row.count > 1 ? ` (×${row.count})` : "";
    lines.push(
      `| ${index + 1} | ${escapeCell(row.kind)} | \`${escapeCell(row.fragment)}\` | ${escapeCell(row.context)} | ${escapeCell(row.note)}${repeated} |`,
    );
  });
  lines.push("");
  return lines.join("\n");
}

// ── Commands ────────────────────────────────────────────────────────────────

const options = parseOptions(rest);

if (command === "model-input") {
  const alphabet = new Set([
    ...(options.alphabet ?? DEFAULT_ALPHABET),
  ]);
  const text = fs.readFileSync(0, "utf8");
  process.stdout.write(modelText(text, alphabet).kept);
  process.exit(0);
}

if (command === "candidates") {
  if (!options.source) fail("candidates needs --source FILE");
  const alphabet = new Set([
    ...(options.alphabet ?? DEFAULT_ALPHABET),
  ]);
  const source = fs.readFileSync(options.source, "utf8");
  let rows = scanSource(source);

  if (options.narrated) {
    const narrated = fs.readFileSync(options.narrated, "utf8");
    rows.push(...scanNarrated(narrated, alphabet));
  }

  rows = dedupe(rows);

  const report = render(rows);
  if (options.out) {
    fs.writeFileSync(options.out, report);
    const counts = new Map();
    for (const row of rows) counts.set(row.kind, (counts.get(row.kind) ?? 0) + 1);
    const summary = [...counts.entries()]
      .map(([kind, count]) => `${kind}: ${count}`)
      .join(", ");
    console.log(
      rows.length === 0
        ? `кандидатов нет -> ${options.out}`
        : `${rows.length} кандидатов (${summary}) -> ${options.out}`,
    );
  } else {
    process.stdout.write(report);
  }
  process.exit(0);
}

fail(`unknown command: ${command ?? "(none)"} (model-input | candidates)`);
