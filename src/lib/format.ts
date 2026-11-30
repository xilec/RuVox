/**
 * Display formatters shared by the queue list and the generation-params
 * dialog. Pure functions — no React, no locale store (callers pass
 * translated units through i18n templates).
 */

/**
 * `75` → `"1:15"`, `3725` → `"1:02:05"` — minutes:seconds below an hour and
 * hours only above it, matching the player's clock. A two-hour recording reads
 * `2:00:35`, not `120:35`.
 */
export function formatDuration(seconds: number): string {
  const total = Math.max(0, Math.floor(seconds));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const ss = s.toString().padStart(2, '0');
  if (h === 0) return `${m}:${ss}`;
  return `${h}:${m.toString().padStart(2, '0')}:${ss}`;
}

/**
 * Sub-minute generation costs keep a decimal: `0.8` → `"0,8"` (ru) / `"0.8"`
 * (en). The unit is supplied by the caller's i18n template, so the separator
 * follows the active locale while nothing else about the number does.
 */
export function formatSeconds(seconds: number, locale: string): string {
  // One decimal in both directions: a whole two seconds is "2,0", not "2",
  // so the column keeps a steady shape.
  return new Intl.NumberFormat(locale, {
    minimumFractionDigits: 1,
    maximumFractionDigits: 1,
  }).format(Math.max(0, seconds));
}

/** `1536000` → `"1.5"` (megabytes with one decimal, for the `{0} МБ` template). */
export function formatMb(bytes: number): string {
  return (bytes / (1024 * 1024)).toFixed(1);
}
