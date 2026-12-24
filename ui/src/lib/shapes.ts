/** Ready-made and animated shapes. The backend (shared with the MCP connector) builds them; this only says what to ask for. */
import type { Crop, MotionKind, ShapeKind, ShapeSpec } from "../types";
import { FULL_CROP } from "./crop";
import { clamp } from "./format";

export const SHAPES: readonly ShapeKind[] = ["callout", "badge", "underline", "pulse", "text", "arrow", "line", "rect", "ellipse", "highlight"];
const MOTIONS: readonly MotionKind[] = ["grow", "draw", "slide", "pop", "fade", "blink"];
const NO_DRAW: readonly ShapeKind[] = ["callout", "badge", "text"];
export const TEXT_SHAPES: readonly ShapeKind[] = ["callout", "badge", "text"];

/** Motions the backend accepts for a shape: a pulse animates itself, and "draw" needs an outline to trace. */
export function motionsFor(shape: ShapeKind): readonly MotionKind[] {
  if (shape === "pulse") return [];
  return NO_DRAW.includes(shape) ? MOTIONS.filter((m) => m !== "draw") : MOTIONS;
}

type P = { x: number; y: number };
const CLICK = 0.01;

export function shapeSpec(shape: ShapeKind, motion: MotionKind | "", text: string, playhead: number, duration: number, place: { p1?: P; p2?: P; aspect?: number; center?: P; crop?: Crop } = {}): ShapeSpec {
  /** `crop`: the visible part; default sizes are relative to it and shapes stay inside it. */
  const { p1, p2 = p1, aspect = 16 / 9, crop: c = FULL_CROP } = place;
  /** Where a shape goes without a pointer (the middle of the visible picture). */
  const center = place.center ?? { x: c.x + c.w / 2, y: c.y + c.h / 2 };
  const right = c.x + c.w;
  const bottom = c.y + c.h;
  // A pulse needs room for one whole ring period.
  const minSpan = shape === "pulse" ? 800 : 500;
  const endMs = Math.min(duration, Math.round(playhead) + 3000);
  const startMs = Math.max(0, Math.min(Math.round(playhead), endMs - minSpan));
  const dragged = !!p1 && !!p2 && (Math.abs(p2.x - p1.x) >= CLICK * c.w || Math.abs(p2.y - p1.y) >= CLICK * c.h);
  const spec: ShapeSpec = { kind: shape, startMs, endMs, x: 0, y: 0, w: 0, h: 0, x2: 0, y2: 0 };

  if (shape === "arrow" || shape === "line") {
    const dx = 0.3 * c.w;
    const dy = (shape === "arrow" ? -0.2 : 0) * c.h;
    const inside = (p: P) => ({ x: clamp(p.x, c.x, right), y: clamp(p.y, c.y, bottom) });
    const a = inside(p1 ?? { x: center.x - dx / 2, y: center.y - dy / 2 });
    // A click starts there and heads back inward when it would leave the picture.
    const b = inside(dragged ? p2! : { x: a.x + dx <= right ? a.x + dx : a.x - dx, y: a.y + dy });
    Object.assign(spec, { x: a.x, y: a.y, x2: b.x, y2: b.y });
  } else if (shape === "pulse") {
    const w = Math.min(dragged ? Math.max(0.02 * c.w, Math.abs(p2!.x - p1!.x)) : 0.12 * c.w, 0.5, c.w, c.h / aspect);
    const h = w * aspect;
    const at = dragged ? { x: (p1!.x + p2!.x) / 2, y: (p1!.y + p2!.y) / 2 } : (p1 ?? center);
    Object.assign(spec, { w, x: clamp(at.x, c.x + w / 2, right - w / 2), y: clamp(at.y, c.y + h / 2, bottom - h / 2) });
  } else if (dragged) {
    // A flat drag still needs a size on both axes.
    const w = Math.max(CLICK * c.w, Math.abs(p2!.x - p1!.x));
    const h = Math.max(CLICK * c.h, Math.abs(p2!.y - p1!.y));
    Object.assign(spec, { w, h, x: clamp(Math.min(p1!.x, p2!.x), c.x, right - w), y: clamp(Math.min(p1!.y, p2!.y), c.y, bottom - h) });
  } else {
    const w = (shape === "badge" ? 0.08 : 0.3) * c.w;
    const h = shape === "badge" ? Math.min(0.5 * c.h, w * aspect) : (shape === "underline" ? 0.06 : 0.14) * c.h;
    const at = p1 ?? center;
    Object.assign(spec, { w, h, x: clamp(at.x - w / 2, c.x, right - w), y: clamp(at.y - h / 2, c.y, bottom - h) });
  }

  // The Highlight tool's marker yellow; a solid cyan box would hide the content.
  if (shape === "highlight") spec.color = "#ffe14d";
  if (TEXT_SHAPES.includes(shape)) spec.text = text;
  if (motion && motionsFor(shape).includes(motion)) spec.motion = motion;
  return spec;
}
