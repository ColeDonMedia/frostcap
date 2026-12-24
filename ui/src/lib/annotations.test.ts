import { describe, expect, it } from "vitest";
import { ANNOTATION_KINDS, annotationAlpha, applyDrag, duplicateAnnotation, handlesOf, hitTest, newAnnotation, visibleAnnotations } from "./annotations";
import type { Annotation } from "../types";

const rect = (over: Partial<Annotation> = {}): Annotation => newAnnotation("rect", "a", 1000, 3000, { x: 0.2, y: 0.2 }, { x: 0.6, y: 0.5 }, over);

describe("newAnnotation", () => {
  it("lists the nine tools", () => {
    expect(ANNOTATION_KINDS).toEqual(["arrow", "line", "text", "rect", "ellipse", "highlight", "spotlight", "blur", "pixelate"]);
  });
  it("builds a normalized box from a drag in any direction", () => {
    const a = newAnnotation("rect", "a", 0, 1000, { x: 0.6, y: 0.5 }, { x: 0.2, y: 0.2 });
    expect(a).toMatchObject({ x: 0.2, y: 0.2 });
    expect(a.w).toBeCloseTo(0.4);
    expect(a.h).toBeCloseTo(0.3);
  });
  it("keeps arrow start and end as drawn (point to point)", () => {
    const a = newAnnotation("arrow", "a", 0, 1000, { x: 0.8, y: 0.1 }, { x: 0.2, y: 0.9 });
    expect(a).toMatchObject({ x: 0.8, y: 0.1, x2: 0.2, y2: 0.9 });
  });
  it("gives a click (no drag) a sensible default size and stays inside 0..1", () => {
    const a = newAnnotation("ellipse", "a", 0, 1000, { x: 0.98, y: 0.98 }, { x: 0.98, y: 0.98 });
    expect(a.w).toBeGreaterThan(0.05);
    expect(a.x + a.w).toBeLessThanOrEqual(1);
    expect(a.y + a.h).toBeLessThanOrEqual(1);
  });
  it("uses schema defaults and per-tool presets", () => {
    const r = rect();
    expect(r).toMatchObject({ color: "#4ed2fb", strokeWidth: 4, fill: false, opacity: 1, strength: 0.5, dim: 0.6, fadeMs: 150, fontSize: 40 });
    expect(newAnnotation("highlight", "h", 0, 1, { x: 0, y: 0 }, { x: 0.3, y: 0.1 })).toMatchObject({ fill: true, opacity: 0.4 });
    expect(newAnnotation("text", "t", 0, 1, { x: 0, y: 0 }, { x: 0.3, y: 0.1 }).text).not.toBe("");
  });
});

describe("visibility and fade", () => {
  const list = Array.from({ length: 10 }, (_, i) => newAnnotation("rect", `a${i}`, i * 10, 10_000, { x: 0, y: 0 }, { x: 0.1, y: 0.1 }));
  it("draws at most 8 at once: the first 8 by start time", () => {
    expect(visibleAnnotations(list, 5000).map((a) => a.id)).toEqual(["a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7"]);
  });
  it("is active from start (inclusive) to end (exclusive); zero length never", () => {
    const a = rect({ start: 1000, end: 2000 });
    expect(visibleAnnotations([a], 999)).toEqual([]);
    expect(visibleAnnotations([a], 1000)).toHaveLength(1);
    expect(visibleAnnotations([a], 2000)).toEqual([]);
    expect(visibleAnnotations([rect({ start: 1000, end: 1000 })], 1000)).toEqual([]);
  });
  it("fades in and out over fadeMs and scales by opacity", () => {
    const a = rect({ start: 1000, end: 3000, fadeMs: 200, opacity: 0.5 });
    expect(annotationAlpha(a, 1000)).toBe(0);
    expect(annotationAlpha(a, 1100)).toBeCloseTo(0.25);
    expect(annotationAlpha(a, 2000)).toBeCloseTo(0.5);
    expect(annotationAlpha(a, 2900)).toBeCloseTo(0.25);
    expect(annotationAlpha(rect({ fadeMs: 0 }), 1000)).toBe(1);
  });
});

describe("hit testing and dragging", () => {
  it("offers 8 handles for boxes and 2 for arrows", () => {
    expect(handlesOf(rect())).toHaveLength(8);
    expect(handlesOf(newAnnotation("arrow", "x", 0, 1, { x: 0.1, y: 0.1 }, { x: 0.5, y: 0.5 })).map((h) => h.handle)).toEqual(["start", "end"]);
  });
  it("hits handles before the body, and the body inside the box", () => {
    const a = rect();
    expect(hitTest(a, 0.2, 0.2, 0.02)).toBe("nw");
    expect(hitTest(a, 0.6, 0.5, 0.02)).toBe("se");
    expect(hitTest(a, 0.4, 0.35, 0.02)).toBe("body");
    expect(hitTest(a, 0.9, 0.9, 0.02)).toBeNull();
  });
  it("hits an arrow along its shaft", () => {
    const a = newAnnotation("arrow", "x", 0, 1, { x: 0.1, y: 0.1 }, { x: 0.5, y: 0.5 });
    expect(hitTest(a, 0.3, 0.3, 0.02)).toBe("body");
    expect(hitTest(a, 0.1, 0.1, 0.02)).toBe("start");
    expect(hitTest(a, 0.9, 0.1, 0.02)).toBeNull();
  });
  it("moves a box and clamps it inside the content", () => {
    const a = applyDrag(rect(), "body", 0.7, 0.7);
    expect(a.x + a.w).toBeCloseTo(1);
    expect(a.y + a.h).toBeCloseTo(1);
    expect(a.w).toBeCloseTo(0.4);
  });
  it("resizes from a corner and keeps a minimum size, never flipping", () => {
    const a = applyDrag(rect(), "se", -0.9, -0.9);
    expect(a.x).toBeCloseTo(0.2);
    expect(a.w).toBeGreaterThan(0);
    const b = applyDrag(rect(), "nw", 0.9, 0.9);
    expect(b.x + b.w).toBeCloseTo(0.6);
    expect(b.w).toBeGreaterThan(0);
  });
  it("moves one arrow end or the whole arrow", () => {
    const a = newAnnotation("arrow", "x", 0, 1, { x: 0.1, y: 0.1 }, { x: 0.5, y: 0.5 });
    expect(applyDrag(a, "end", 0.2, 0)).toMatchObject({ x: 0.1, x2: 0.7 });
    const m = applyDrag(a, "body", 0.1, 0.1);
    expect(m).toMatchObject({ x: 0.2, y: 0.2 });
    expect(m.x2).toBeCloseTo(0.6);
    expect(applyDrag(a, "body", 5, 0).x2).toBe(1); // clamps without distorting the shape
  });
});

describe("line tool", () => {
  const line = () => newAnnotation("line", "l", 0, 1000, { x: 0.8, y: 0.1 }, { x: 0.2, y: 0.9 });
  it("keeps its two ends like an arrow", () => {
    expect(line()).toMatchObject({ kind: "line", x: 0.8, y: 0.1, x2: 0.2, y2: 0.9 });
  });
  it("has two end handles, hits along its length and moves by an end", () => {
    const a = line();
    expect(handlesOf(a).map((h) => h.handle)).toEqual(["start", "end"]);
    expect(hitTest(a, 0.5, 0.5, 0.02)).toBe("body");
    const moved = applyDrag(a, "end", 0.1, 0);
    expect(moved.x).toBe(0.8);
    expect(moved.x2).toBeCloseTo(0.3);
    expect(duplicateAnnotation(a, "d")).toMatchObject({ kind: "line", id: "d" });
  });
});

describe("duplicateAnnotation", () => {
  it("copies with a new id, offset a little and kept inside 0..1", () => {
    const a = rect({ x: 0.9, w: 0.1 });
    const d = duplicateAnnotation(a, "new");
    expect(d.id).toBe("new");
    expect(d.kind).toBe(a.kind);
    expect(d.x + d.w).toBeLessThanOrEqual(1);
  });
});

describe("annotations on a cropped recording", () => {
  const crop = { x: 0.5, y: 0.5, w: 0.2, h: 0.2 };
  const corner = { x: 0.7, y: 0.7 };

  it("scales the smallest size a handle drag allows", () => {
    const a = { ...newAnnotation("rect", "a", 0, 1000, corner, corner, {}, crop), x: 0.55, y: 0.55, w: 0.02, h: 0.006, x2: 0.57, y2: 0.556 };
    const tiny = { x: 0.5, y: 0.5, w: 0.1, h: 0.1 };
    expect(applyDrag(a, "s", 0, 0, tiny).h).toBeCloseTo(0.006, 9);
    expect(applyDrag(a, "s", 0, -1, tiny).h).toBeCloseTo(0.002, 9);
    expect(applyDrag(a, "e", -1, 0, tiny).w).toBeCloseTo(0.002, 9);
  });

  it("gives a click a size relative to the crop and keeps it inside", () => {
    const a = newAnnotation("rect", "a", 0, 1000, corner, corner, {}, crop);
    expect(a.w).toBeCloseTo(0.04, 9);
    expect(a.h).toBeCloseTo(0.03, 9);
    expect(a.x + a.w).toBeCloseTo(0.7, 9);
    expect(a.y + a.h).toBeCloseTo(0.7, 9);
    const l = newAnnotation("arrow", "l", 0, 1000, corner, corner, {}, crop);
    for (const v of [l.x, l.x2, l.y, l.y2]) {
      expect(v).toBeGreaterThanOrEqual(0.5);
      expect(v).toBeLessThanOrEqual(0.7 + 1e-9);
    }
    expect(l.w).toBeCloseTo(0.03, 9);
    expect(l.h).toBeCloseTo(0.02, 9);
  });

  it("measures click against drag relative to the crop", () => {
    const a = newAnnotation("rect", "a", 0, 1000, { x: 0.55, y: 0.55 }, { x: 0.56, y: 0.56 }, {}, crop);
    expect(a.w).toBeCloseTo(0.01, 9);
  });

  it("takes a separate vertical pick tolerance", () => {
    const r = newAnnotation("rect", "a", 0, 1000, { x: 0.2, y: 0.2 }, { x: 0.6, y: 0.5 });
    expect(hitTest(r, 0.608, 0.5, 0.01, 0.001)).toBe("se");
    expect(hitTest(r, 0.6, 0.508, 0.01, 0.001)).toBeNull();
    const l = newAnnotation("line", "l", 0, 1000, { x: 0.2, y: 0.2 }, { x: 0.6, y: 0.2 });
    expect(hitTest(l, 0.4, 0.208, 0.01, 0.001)).toBeNull();
    expect(hitTest(l, 0.4, 0.2008, 0.01, 0.001)).toBe("body");
  });
});
