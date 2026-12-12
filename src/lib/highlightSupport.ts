/**
 * Feature detection for the CSS Custom Highlight API.
 *
 * The viewer paints the active word through `CSS.highlights` (a registry of
 * styled `Range`s) so that nothing in the rendered content is mutated while
 * playing. Engines without the API (older WebKitGTK) fall back to a class on a
 * per-word anchor, which is why the renderers need to know which layout to
 * emit — hence a function rather than a build-time constant: the renderers and
 * the painter must always agree.
 *
 * Support floor: Chromium 105+, Safari 17.2+, WebKitGTK 2.42+, Firefox 140+.
 */
export function hasHighlightApi(): boolean {
  return (
    typeof CSS !== 'undefined' &&
    CSS.highlights != null &&
    typeof Highlight === 'function'
  );
}
