import type { EntryFormat } from './tauri';
import { detectFormat } from './detectFormat';

/**
 * Outcome of the Add-button flow decision (preview-dialog spec,
 * "Add flow gating"). Kept pure so the whole matrix is unit-testable
 * without mounting AppShell.
 *
 * `direct-plain.format` is set only by the import flow (importFlow.ts),
 * where the entry format comes from the source's extension rather than the
 * clipboard defaults; the clipboard paths leave it undefined and the ingest
 * seam detects the source format, so the entry records what it was ingested
 * as instead of staying unclassified. The same split applies to
 * `preview.format`: imports preselect their routed format in the dialog
 * (text-import spec, "Import format routing"), while clipboard previews
 * omit it and the dialog opens in the auto-detect mode (preview-dialog
 * spec, "Source format selection").
 */
export type AddAction =
  | { kind: 'empty' }
  | { kind: 'preview'; text: string; format?: EntryFormat; plainFallback: string | null; sourcePath?: string }
  | { kind: 'direct-html'; html: string; plainFallback: string | null; sourcePath?: string }
  | { kind: 'direct-plain'; text: string; format?: EntryFormat; sourcePath?: string };

/**
 * Maps the clipboard probe results to the next step of the Add flow.
 *
 * - `html` — the raw `text/html` flavor, or null when the webview cannot
 *   read it (Linux WebKitGTK) or the flavor is absent/blank.
 * - `plain` — the plugin `readText` result; '' means empty or unreadable.
 *
 * With the preview gate enabled, HTML content opens the dialog too — it
 * must not bypass the gate (on WebView2 `navigator.clipboard.read()`
 * succeeds, so without this the dialog would never appear on Windows).
 * The `preview` variant also carries `plainFallback` when the dialog is
 * opened from an auto-detected HTML flavor and a plain flavor exists:
 * markup that yields no readable text then falls back to the plain text,
 * exactly like the ungated direct path. An explicit `html` selector choice
 * in a dialog opened with plain text carries no fallback (`null`) and a
 * failed extraction stays a red error (preview-dialog spec).
 */
export function resolveAddAction(input: {
  html: string | null;
  plain: string;
  previewEnabled: boolean;
}): AddAction {
  const html = input.html !== null && input.html.trim() ? input.html : null;
  const plain = input.plain.trim() ? input.plain : null;

  if (input.previewEnabled) {
    if (html !== null) {
      return { kind: 'preview', text: html, plainFallback: plain };
    }
    if (plain !== null) {
      return { kind: 'preview', text: plain, plainFallback: null };
    }
    return { kind: 'empty' };
  }

  if (html !== null) return { kind: 'direct-html', html, plainFallback: plain };
  if (plain !== null) return { kind: 'direct-plain', text: plain };
  return { kind: 'empty' };
}

/**
 * Source format recorded on a new entry (preview-dialog spec, "Add flow
 * gating"). An explicit format wins: the preview dialog's effective format,
 * the import route and the HTML path already know what they ingested. A
 * sanitized `html_source` without an explicit format still identifies an
 * HTML source. Otherwise the dialog-less Add paths classify the text with
 * the shared detector, so the entry records what it was ingested as instead
 * of staying unclassified.
 */
export function sourceFormatFor(
  text: string,
  format?: EntryFormat,
  htmlSource?: string,
): EntryFormat {
  if (format !== undefined) return format;
  if (htmlSource) return 'html';
  return detectFormat(text);
}
