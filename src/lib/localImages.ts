import { commands } from './tauri';

/**
 * Relative image URLs in an imported document cannot be resolved by the
 * webview: its origin is the app shell, not the document's folder. The
 * backend serves them as data URIs from the entry's asset folder (or, in
 * absolute mode, from the guarded source directory). This module applies
 * those URIs to the rendered DOM only — stored text is never rewritten.
 */
const uriCache = new Map<string, string>();

export function isLocalImageSrc(src: string): boolean {
  if (!src || src.startsWith('//')) return false;
  const colon = src.indexOf(':');
  if (colon < 0) return true;
  const scheme = src.slice(0, colon);
  if (!/^[a-zA-Z]/.test(scheme)) return false;
  return !/^[a-zA-Z][a-zA-Z0-9+.-]*$/.test(scheme);
}

/**
 * Replace relative image sources in `root` with resolved data URIs.
 * `isCancelled` lets the caller abandon in-flight reads when the content
 * changes. The returned function restores authored `src` values.
 */
export async function resolveLocalImages(
  root: HTMLElement,
  entryId: string,
  isCancelled: () => boolean,
): Promise<() => void> {
  const images = Array.from(root.querySelectorAll<HTMLImageElement>('img[src]'));
  const restored = new Map<HTMLImageElement, string>();

  await Promise.all(
    images.map(async (img) => {
      const authored = img.getAttribute('src');
      if (!authored || !isLocalImageSrc(authored)) return;
      const key = `${entryId}\0${authored}`;
      let uri = uriCache.get(key);
      if (uri === undefined) {
        try {
          uri = await commands.readLocalImage(entryId, authored);
        } catch {
          // Missing or unreadable image: leave the authored URL in place.
          return;
        }
        uriCache.set(key, uri);
      }
      if (isCancelled()) return;
      img.setAttribute('data-orig-src', authored);
      img.setAttribute('src', uri);
      restored.set(img, authored);
    }),
  );

  return () => {
    for (const [img, authored] of restored) {
      img.setAttribute('src', authored);
      img.removeAttribute('data-orig-src');
    }
  };
}
