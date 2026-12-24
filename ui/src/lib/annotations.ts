/** Annotation model helpers: creation, fading, picking and dragging (pure; the canvas drawing lives in lib/render.ts). */
import type { Annotation, AnnotationKind, Crop } from "../types";
import { LIMITS } from "../backend";
import { FULL_CROP } from "./crop";
import { clamp } from "./format";

export const ANNOTATION_KINDS: AnnotationKind[] = ["arrow", "line", "text", "rect", "ellipse", "highlight", "spotlight", "blur", "pixelate"];

/** Arrows and lines are drawn point to point (two end handles) rather than as a box. */
export const isSegment = (kind: AnnotationKind): boolean => kind === "arrow" || kind === "line";

const MIN_SIZE = 0.02;
type P = { x: number; y: number };

const DEFAULT_SIZE: Record<AnnotationKind, [number, number]> = {
  arrow: [0.15, 0.1],
  line: [0.15, 0.1],
  text: [0.3, 0.12],
  rect: [0.2, 0.15],
  ellipse: [0.2, 0.15],
  highlight: [0.25, 0.08],
  spotlight: [0.25, 0.2],
  blur: [0.2, 0.12],
  pixelate: [0.2, 0.12],
};

const bbox = (a: Pick<Annotation, "x" | "y" | "x2" | "y2">) => ({ x: Math.min(a.x, a.x2), y: Math.min(a.y, a.y2), w: Math.abs(a.x2 - a.x), h: Math.abs(a.y2 - a.y) });

/**
 * A new annotation from a drag between two content points (0..1). A plain click gets a default size, relative to the
 * visible picture (`crop`) and kept inside it.
 */
export function newAnnotation(kind: AnnotationKind, id: string, start: number, end: number, p1: P, p2: P, over: Partial<Annotation> = {}, crop: Crop = FULL_CROP): Annotation {
  const dw = DEFAULT_SIZE[kind][0] * crop.w;
  const dh = DEFAULT_SIZE[kind][1] * crop.h;
  let { x, y } = p1;
  let { x: x2, y: y2 } = p2;
  const clicked = Math.abs(x2 - x) < MIN_SIZE * crop.w && Math.abs(y2 - y) < MIN_SIZE * crop.h;
  const fitX = (v: number) => clamp(v, crop.x, crop.x + crop.w - dw);
  const fitY = (v: number) => clamp(v, crop.y, crop.y + crop.h - dh);
  let box: { x: number; y: number; w: number; h: number };
  if (isSegment(kind)) {
    if (clicked) {
      x = fitX(x);
      y = fitY(y);
      x2 = x + dw;
      y2 = y + dh;
    }
    box = bbox({ x, y, x2, y2 });
  } else if (clicked) {
    box = { x: fitX(x), y: fitY(y), w: dw, h: dh };
    x = box.x;
    y = box.y;
    x2 = box.x + dw;
    y2 = box.y + dh;
  } else {
    box = bbox({ x, y, x2, y2 });
  }
  const base: Annotation = {
    id,
    kind,
    start,
    end,
    x: isSegment(kind) ? x : box.x,
    y: isSegment(kind) ? y : box.y,
    w: box.w,
    h: box.h,
    x2: isSegment(kind) ? x2 : box.x + box.w,
    y2: isSegment(kind) ? y2 : box.y + box.h,
    color: "#4ed2fb",
    strokeWidth: 4,
    fill: false,
    text: kind === "text" ? "Text" : "",
    fontSize: 40,
    opacity: 1,
    strength: 0.5,
    dim: 0.6,
    cornerRadius: 0,
    fadeMs: 150,
  };
  if (kind === "highlight") Object.assign(base, { fill: true, opacity: 0.4, color: "#ffe14d" });
  return { ...base, ...over };
}

/** Active at t (start inclusive, end exclusive), the first 8 by start time (what the exporter draws). */
export function visibleAnnotations(list: Annotation[], t: number): Annotation[] {
  return list
    .filter((a) => a.end > a.start && t >= a.start && t < a.end)
    .sort((a, b) => a.start - b.start)
    .slice(0, LIMITS.maxAnnotationsDrawn);
}

/** Fade in and out over `fadeMs` (at most half the duration), times opacity. */
export function annotationAlpha(a: Annotation, t: number): number {
  if (a.end <= a.start) return 0;
  const fade = Math.min(a.fadeMs, (a.end - a.start) / 2);
  const k = fade > 0 ? Math.min(1, (t - a.start) / fade, (a.end - t) / fade) : 1;
  return clamp(k, 0, 1) * a.opacity;
}

export type Handle = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w" | "start" | "end" | "body";

export function handlesOf(a: Annotation): { handle: Handle; x: number; y: number }[] {
  if (isSegment(a.kind))
    return [
      { handle: "start", x: a.x, y: a.y },
      { handle: "end", x: a.x2, y: a.y2 },
    ];
  const r = a.x + a.w;
  const b = a.y + a.h;
  const mx = a.x + a.w / 2;
  const my = a.y + a.h / 2;
  return [
    { handle: "nw", x: a.x, y: a.y },
    { handle: "n", x: mx, y: a.y },
    { handle: "ne", x: r, y: a.y },
    { handle: "e", x: r, y: my },
    { handle: "se", x: r, y: b },
    { handle: "s", x: mx, y: b },
    { handle: "sw", x: a.x, y: b },
    { handle: "w", x: a.x, y: my },
  ];
}

function distToSegment(px: number, py: number, ax: number, ay: number, bx: number, by: number): number {
  const dx = bx - ax;
  const dy = by - ay;
  const len2 = dx * dx + dy * dy;
  const k = len2 ? clamp(((px - ax) * dx + (py - ay) * dy) / len2, 0, 1) : 0;
  return Math.hypot(px - (ax + k * dx), py - (ay + k * dy));
}

/** Handle under the point (within `tol`, `tolY` vertically), else "body" when on the shape, else null. */
export function hitTest(a: Annotation, x: number, y: number, tol: number, tolY = tol): Handle | null {
  for (const h of handlesOf(a)) if (Math.abs(h.x - x) <= tol && Math.abs(h.y - y) <= tolY) return h.handle;
  const k = tol / tolY;
  if (isSegment(a.kind)) return distToSegment(x, y * k, a.x, a.y * k, a.x2, a.y2 * k) <= tol ? "body" : null;
  return x >= a.x && x <= a.x + a.w && y >= a.y && y <= a.y + a.h ? "body" : null;
}

/**
 * Moves the whole annotation or one handle by (dx, dy) in content units; always stays inside 0..1.
 * The smallest size a resize allows is relative to the visible picture (`crop`).
 */
export function applyDrag(a: Annotation, handle: Handle, dx: number, dy: number, crop: Crop = FULL_CROP): Annotation {
  if (isSegment(a.kind)) {
    if (handle === "start") return withBox({ ...a, x: clamp(a.x + dx, 0, 1), y: clamp(a.y + dy, 0, 1) });
    if (handle === "end") return withBox({ ...a, x2: clamp(a.x2 + dx, 0, 1), y2: clamp(a.y2 + dy, 0, 1) });
    const mx = clamp(dx, -Math.min(a.x, a.x2), 1 - Math.max(a.x, a.x2));
    const my = clamp(dy, -Math.min(a.y, a.y2), 1 - Math.max(a.y, a.y2));
    return withBox({ ...a, x: a.x + mx, y: a.y + my, x2: a.x2 + mx, y2: a.y2 + my });
  }
  if (handle === "body") return boxed(a, clamp(a.x + dx, 0, 1 - a.w), clamp(a.y + dy, 0, 1 - a.h), a.w, a.h);
  let left = a.x;
  let top = a.y;
  let right = a.x + a.w;
  let bottom = a.y + a.h;
  const minW = MIN_SIZE * crop.w;
  const minH = MIN_SIZE * crop.h;
  if (handle.includes("w")) left = clamp(left + dx, 0, right - minW);
  if (handle.includes("e")) right = clamp(right + dx, left + minW, 1);
  if (handle.includes("n")) top = clamp(top + dy, 0, bottom - minH);
  if (handle.includes("s")) bottom = clamp(bottom + dy, top + minH, 1);
  return boxed(a, left, top, right - left, bottom - top);
}

function boxed(a: Annotation, x: number, y: number, w: number, h: number): Annotation {
  return { ...a, x, y, w, h, x2: x + w, y2: y + h };
}

function withBox(a: Annotation): Annotation {
  const b = bbox(a);
  return { ...a, w: b.w, h: b.h };
}

/** A copy offset a little (still inside 0..1) with a new id. */
export function duplicateAnnotation(a: Annotation, id: string): Annotation {
  const off = 0.02;
  if (isSegment(a.kind)) {
    const d = clamp(off, 0, Math.min(1 - a.x, 1 - a.x2, 1 - a.y, 1 - a.y2));
    return withBox({ ...a, id, x: a.x + d, y: a.y + d, x2: a.x2 + d, y2: a.y2 + d });
  }
  return boxed({ ...a, id }, clamp(a.x + off, 0, 1 - a.w), clamp(a.y + off, 0, 1 - a.h), a.w, a.h);
}
