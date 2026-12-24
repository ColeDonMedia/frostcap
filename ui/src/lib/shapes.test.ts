import { describe, expect, it } from "vitest";
import { SHAPES, motionsFor, shapeSpec } from "./shapes";

describe("shape presets", () => {
  it("lists the composites first, then the basic shapes that can animate", () => {
    expect(SHAPES).toEqual(["callout", "badge", "underline", "pulse", "text", "arrow", "line", "rect", "ellipse", "highlight"]);
  });

  it("offers only the motions the backend accepts for each shape", () => {
    expect(motionsFor("pulse")).toEqual([]);
    expect(motionsFor("callout")).toEqual(["grow", "slide", "pop", "fade", "blink"]);
    expect(motionsFor("badge")).not.toContain("draw");
    expect(motionsFor("text")).not.toContain("draw");
    for (const s of ["arrow", "line", "underline", "rect", "ellipse", "highlight"] as const) expect(motionsFor(s)).toContain("draw");
  });

  it("places the shape at the playhead for up to 3 s, inside the recording", () => {
    expect(shapeSpec("rect", "", "", 1000.4, 10_000)).toMatchObject({ kind: "rect", startMs: 1000, endMs: 4000 });
    expect(shapeSpec("rect", "", "", 9000, 10_000)).toMatchObject({ startMs: 9000, endMs: 10_000 });
    expect(shapeSpec("rect", "", "", 10_000, 10_000)).toMatchObject({ startMs: 9500, endMs: 10_000 });
    expect(shapeSpec("rect", "", "", 0, 300)).toMatchObject({ startMs: 0, endMs: 300 });
  });

  it("sends text only where it is drawn and a motion only where it applies", () => {
    expect(shapeSpec("callout", "pop", "Click here", 0, 10_000)).toMatchObject({ text: "Click here", motion: "pop" });
    expect(shapeSpec("rect", "", "ignored", 0, 10_000)).not.toHaveProperty("text");
    expect(shapeSpec("rect", "", "", 0, 10_000)).not.toHaveProperty("motion");
    expect(shapeSpec("pulse", "pop", "", 0, 10_000)).not.toHaveProperty("motion");
    expect(shapeSpec("badge", "draw", "1", 0, 10_000)).not.toHaveProperty("motion");
  });

  it("gives a highlight the same colour as the Highlight tool", () => {
    expect(shapeSpec("highlight", "", "", 0, 10_000)).toMatchObject({ color: "#ffe14d" });
    // The renderers already draw a highlight at 40%; sending opacity too would dim it twice.
    expect(shapeSpec("highlight", "", "", 0, 10_000)).not.toHaveProperty("opacity");
    expect(shapeSpec("rect", "", "", 0, 10_000)).not.toHaveProperty("color");
  });

  it("gives a pulse a centre and a width, everything else a centred box or segment", () => {
    expect(shapeSpec("pulse", "", "", 0, 10_000)).toMatchObject({ x: 0.5, y: 0.5, w: 0.12 });
    const r = shapeSpec("rect", "", "", 0, 10_000);
    expect(r.x + r.w / 2).toBeCloseTo(0.5);
    const a = shapeSpec("arrow", "", "", 0, 10_000);
    expect((a.x + a.x2) / 2).toBeCloseTo(0.5);
    expect(a.x2).toBeGreaterThan(a.x);
  });
});

describe("shape placement from a drag on the preview", () => {
  const at = (s: Parameters<typeof shapeSpec>[0], p1: { x: number; y: number }, p2 = p1) => shapeSpec(s, "", "Hi", 0, 10_000, { p1, p2 });

  it("uses the dragged box in any direction", () => {
    const r = at("rect", { x: 0.6, y: 0.5 }, { x: 0.2, y: 0.3 });
    expect([r.x, r.y, r.w, r.h]).toEqual([0.2, 0.3, expect.closeTo(0.4), expect.closeTo(0.2)]);
  });

  it("gives a flat drag enough size for the backend to draw it", () => {
    const r = at("rect", { x: 0.2, y: 1 }, { x: 0.6, y: 1 });
    expect(r.h).toBeGreaterThanOrEqual(0.01);
    expect(r.y + r.h).toBeLessThanOrEqual(1);
    const v = at("underline", { x: 1, y: 0.2 }, { x: 1, y: 0.6 });
    expect(v.w).toBeGreaterThanOrEqual(0.01);
    expect(v.x + v.w).toBeLessThanOrEqual(1);
  });

  it("keeps a segment's direction", () => {
    expect(at("arrow", { x: 0.6, y: 0.5 }, { x: 0.2, y: 0.3 })).toMatchObject({ x: 0.6, y: 0.5, x2: 0.2, y2: 0.3 });
  });

  it("puts a default size at a click and keeps it on screen", () => {
    const r = at("callout", { x: 0.99, y: 0.99 });
    expect(r.w).toBeGreaterThan(0.1);
    expect(r.x + r.w).toBeLessThanOrEqual(1);
    expect(r.y + r.h).toBeLessThanOrEqual(1);
    const a = at("line", { x: 0.95, y: 0.5 });
    expect(a.x2).toBeLessThanOrEqual(1);
    expect(a.x2).not.toBe(a.x);
  });

  it("keeps every pulse ring on screen", () => {
    const p = shapeSpec("pulse", "", "", 0, 10_000, { p1: { x: 0, y: 1 }, p2: { x: 0, y: 1 }, aspect: 16 / 9 });
    expect(p.x - p.w / 2).toBeGreaterThanOrEqual(0);
    expect(p.y + (p.w * (16 / 9)) / 2).toBeLessThanOrEqual(1 + 1e-9);
  });
});

describe("placing on a cropped recording", () => {
  const center = { x: 0.2, y: 0.3 };
  it("centres a placed-by-default shape in the visible part", () => {
    const r = shapeSpec("rect", "", "", 0, 10_000, { center });
    expect(r.x + r.w / 2).toBeCloseTo(0.2, 9);
    expect(r.y + r.h / 2).toBeCloseTo(0.3, 9);
    const a = shapeSpec("line", "", "", 0, 10_000, { center });
    expect((a.x + a.x2) / 2).toBeCloseTo(0.2, 9);
    expect(a.y).toBeCloseTo(0.3, 9);
    const pulse = shapeSpec("pulse", "", "", 0, 10_000, { center });
    expect([pulse.x, pulse.y]).toEqual([0.2, 0.3]);
  });
});

describe("shapes stay inside the crop and scale with it", () => {
  const inside = (c: { x: number; y: number; w: number; h: number }, x: number, y: number) => {
    expect(x).toBeGreaterThanOrEqual(c.x - 1e-9);
    expect(x).toBeLessThanOrEqual(c.x + c.w + 1e-9);
    expect(y).toBeGreaterThanOrEqual(c.y - 1e-9);
    expect(y).toBeLessThanOrEqual(c.y + c.h + 1e-9);
  };

  it("keeps both ends of a line or arrow inside", () => {
    for (const crop of [{ x: 0, y: 0, w: 0.2, h: 0.2 }, { x: 0.8, y: 0.9, w: 0.2, h: 0.1 }]) {
      const corner = { x: crop.x + crop.w, y: crop.y + crop.h };
      for (const kind of ["line", "arrow"] as const) {
        for (const place of [{ crop }, { crop, p1: corner }, { crop, p1: { x: crop.x, y: crop.y } }]) {
          const s = shapeSpec(kind, "", "", 0, 10_000, place);
          inside(crop, s.x, s.y);
          inside(crop, s.x2, s.y2);
          expect(Math.abs(s.x2 - s.x)).toBeCloseTo(0.3 * crop.w, 9);
        }
      }
    }
  });

  it("scales default sizes by the crop and keeps boxes inside it", () => {
    const crop = { x: 0.5, y: 0.5, w: 0.5, h: 0.4 };
    const r = shapeSpec("rect", "", "", 0, 10_000, { crop, p1: { x: 1, y: 0.9 } });
    expect([r.w, r.h]).toEqual([0.15, 0.14 * 0.4]);
    inside(crop, r.x, r.y);
    inside(crop, r.x + r.w, r.y + r.h);
    const centred = shapeSpec("badge", "", "1", 0, 10_000, { crop });
    expect(centred.x + centred.w / 2).toBeCloseTo(0.75, 9);
    expect(centred.y + centred.h / 2).toBeCloseTo(0.7, 9);
    expect(centred.w).toBeCloseTo(0.04, 9);
    const pulse = shapeSpec("pulse", "", "", 0, 10_000, { crop, p1: { x: 1, y: 0.9 } });
    expect(pulse.w).toBeCloseTo(0.06, 9);
    inside(crop, pulse.x + pulse.w / 2, pulse.y + (pulse.w * (16 / 9)) / 2);
  });

  it("treats a small drag in a small crop as a drag", () => {
    const crop = { x: 0.4, y: 0.4, w: 0.1, h: 0.1 };
    const s = shapeSpec("rect", "", "", 0, 10_000, { crop, p1: { x: 0.41, y: 0.41 }, p2: { x: 0.415, y: 0.418 } });
    expect(s.w).toBeCloseTo(0.005, 9);
    expect(s.h).toBeCloseTo(0.008, 9);
  });
});
