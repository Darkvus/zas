import { api } from "./api";

const cache = new Map<string, Promise<string>>();

/** Draws the raw picture of an icon (two sizes, then RGBA pixels) as an image address. */
function toUrl(bytes: ArrayBuffer): string {
  const [width = 0, height = 0] = new Uint32Array(bytes, 0, 2);
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("no canvas");
  const pixels = new Uint8ClampedArray(bytes, 8, width * height * 4);
  ctx.putImageData(new ImageData(pixels, width, height), 0, 0);
  return canvas.toDataURL("image/png");
}

/** The icon of an application, read once. A failure is not remembered, so a later try can work. */
export function appIconUrl(id: string): Promise<string> {
  const known = cache.get(id);
  if (known) return known;
  const loading = api.appIcon(id).then(toUrl);
  cache.set(id, loading);
  loading.catch(() => cache.delete(id));
  return loading;
}
