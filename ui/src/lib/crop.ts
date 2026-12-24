/**
 * Non-destructive crop of the screen recording. The rectangle is in fractions of the full source frame
 * (frostcap-project `CropRect`); no crop is `undefined`. Zoom, annotation and cursor coordinates stay
 * relative to the full frame.
 */
import type { Crop, Project } from "../types";

export const FULL_CROP: Crop = { x: 0, y: 0, w: 1, h: 1 };
/** Smallest crop side (frostcap-project `MIN_CROP`). */
const MIN = 0.1;
export const CROP_PRESETS = ["original", "16:9", "1:1", "4:3", "9:16"] as const;
export type CropPreset = (typeof CROP_PRESETS)[number];
export type CropEdge = "left" | "top" | "right" | "bottom";

/** Six decimals: 1 - 0.9 must be 0.1, not a hair under the minimum. */
const round = (v: number) => Math.round(v * 1e6) / 1e6;
const clamp = (v: number, lo: number, hi: number, def: number) => (Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : def);

/** The nearest rectangle the backend accepts; the whole frame is `undefined`. */
export function normalizeCrop(c: Crop | undefined): Crop | undefined {
  if (!c) return undefined;
  const w = round(clamp(c.w, MIN, 1, 1));
  const h = round(clamp(c.h, MIN, 1, 1));
  const x = round(Math.min(clamp(c.x, 0, 1 - MIN, 0), 1 - w));
  const y = round(Math.min(clamp(c.y, 0, 1 - MIN, 0), 1 - h));
  return w === 1 && h === 1 ? undefined : { x, y, w, h };
}

/** The largest centred rectangle of a preset's pixel aspect. */
export function aspectCrop(preset: CropPreset, srcW: number, srcH: number): Crop | undefined {
  if (preset === "original") return undefined;
  const [aw, ah] = preset.split(":").map(Number);
  const k = aw / ah / (srcW / srcH); // wanted aspect relative to the source
  const w = Math.max(MIN, Math.min(1, k));
  const h = Math.max(MIN, Math.min(1, 1 / k));
  return normalizeCrop({ x: (1 - w) / 2, y: (1 - h) / 2, w, h });
}

/** Which preset the rectangle is, or "custom". */
export function presetOf(c: Crop | undefined, srcW: number, srcH: number): CropPreset | "custom" {
  if (!c) return "original";
  const same = (a: Crop) => (["x", "y", "w", "h"] as const).every((k) => Math.abs(a[k] - c[k]) < 1e-4);
  return CROP_PRESETS.find((p) => same(aspectCrop(p, srcW, srcH) ?? FULL_CROP)) ?? "custom";
}

/** The crop as percentages cut off each edge. */
export function cropInsets(c: Crop = FULL_CROP): Record<CropEdge, number> {
  const pct = (v: number) => Math.round(v * 1000) / 10;
  return { left: pct(c.x), top: pct(c.y), right: pct(1 - c.x - c.w), bottom: pct(1 - c.y - c.h) };
}

/** Moves one edge to `pct` percent in from its side; the opposite edge stays put. */
export function setCropInset(c: Crop | undefined, edge: CropEdge, pct: number): Crop | undefined {
  if (!Number.isFinite(pct)) return c;
  const { x, y, w, h } = c ?? FULL_CROP;
  let [l, t, r, b] = [x, y, x + w, y + h];
  const v = pct / 100;
  if (edge === "left") l = clamp(v, 0, r - MIN, l);
  else if (edge === "top") t = clamp(v, 0, b - MIN, t);
  else if (edge === "right") r = clamp(1 - v, l + MIN, 1, r);
  else b = clamp(1 - v, t + MIN, 1, b);
  return normalizeCrop({ x: l, y: t, w: r - l, h: b - t });
}

/** Pixel size of the visible picture: what export sizes derive from. */
export function croppedSize(p: { media: Pick<Project["media"], "width" | "height">; crop?: Crop }) {
  const c = p.crop ?? FULL_CROP;
  const px = (full: number, part: number) => Math.max(2, Math.round(full * part));
  return { width: px(p.media.width, c.w), height: px(p.media.height, c.h) };
}
