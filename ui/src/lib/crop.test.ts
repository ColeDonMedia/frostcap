import { describe, expect, it } from "vitest";
import { aspectCrop, cropInsets, croppedSize, normalizeCrop, presetOf, setCropInset } from "./crop";

describe("aspectCrop (centred presets in source pixels)", () => {
  it("takes the largest centred rectangle of the pixel aspect", () => {
    expect(aspectCrop("1:1", 1920, 1080)).toEqual({ x: 0.21875, y: 0, w: 0.5625, h: 1 });
    expect(aspectCrop("16:9", 1000, 1000)).toEqual({ x: 0, y: 0.21875, w: 1, h: 0.5625 });
    const tall = aspectCrop("9:16", 1920, 1080)!;
    expect((tall.w * 1920) / (tall.h * 1080)).toBeCloseTo(9 / 16, 4);
    const four = aspectCrop("4:3", 1920, 1080)!;
    expect((four.w * 1920) / (four.h * 1080)).toBeCloseTo(4 / 3, 4);
  });

  it("is no crop for Original and for the source's own aspect", () => {
    expect(aspectCrop("original", 1920, 1080)).toBeUndefined();
    expect(aspectCrop("16:9", 1920, 1080)).toBeUndefined();
  });

  it("never goes under the minimum side", () => {
    expect(aspectCrop("9:16", 10_000, 500)!.w).toBe(0.1);
  });

  it("names the preset a rectangle matches", () => {
    expect(presetOf(undefined, 1920, 1080)).toBe("original");
    expect(presetOf(aspectCrop("9:16", 1920, 1080), 1920, 1080)).toBe("9:16");
    expect(presetOf({ x: 0.1, y: 0, w: 0.5, h: 1 }, 1920, 1080)).toBe("custom");
  });
});

describe("edge insets (percent)", () => {
  it("reads the four edges", () => {
    expect(cropInsets(undefined)).toEqual({ left: 0, top: 0, right: 0, bottom: 0 });
    expect(cropInsets({ x: 0.1, y: 0.2, w: 0.6, h: 0.5 })).toEqual({ left: 10, top: 20, right: 30, bottom: 30 });
  });

  it("moves one edge and keeps the opposite one fixed", () => {
    const c = { x: 0.1, y: 0.2, w: 0.6, h: 0.5 };
    expect(setCropInset(c, "left", 30)).toEqual({ x: 0.3, y: 0.2, w: 0.4, h: 0.5 });
    expect(setCropInset(c, "right", 0)).toEqual({ x: 0.1, y: 0.2, w: 0.9, h: 0.5 });
    expect(setCropInset(c, "top", 0)).toEqual({ x: 0.1, y: 0, w: 0.6, h: 0.7 });
    expect(setCropInset(c, "bottom", 50)).toEqual({ x: 0.1, y: 0.2, w: 0.6, h: 0.3 });
  });

  it("keeps at least a tenth of the picture, without float dust", () => {
    expect(setCropInset(undefined, "left", 100)).toEqual({ x: 0.9, y: 0, w: 0.1, h: 1 });
    expect(setCropInset(undefined, "right", 100)).toEqual({ x: 0, y: 0, w: 0.1, h: 1 });
    expect(setCropInset(undefined, "top", Number.NaN)).toBeUndefined();
  });

  it("returns no crop once every edge is back at 0", () => {
    expect(setCropInset({ x: 0.1, y: 0, w: 0.9, h: 1 }, "left", 0)).toBeUndefined();
  });
});

describe("normalizeCrop / croppedSize", () => {
  it("clamps to what the backend accepts", () => {
    expect(normalizeCrop({ x: -1, y: 2, w: 5, h: 0 })).toEqual({ x: 0, y: 0.9, w: 1, h: 0.1 });
    expect(normalizeCrop({ x: 0, y: 0, w: 1, h: 1 })).toBeUndefined();
    expect(normalizeCrop(undefined)).toBeUndefined();
  });

  it("sizes the visible picture like the exporter", () => {
    const media = { width: 2000, height: 1000 };
    expect(croppedSize({ media })).toEqual({ width: 2000, height: 1000 });
    expect(croppedSize({ media, crop: { x: 0.25, y: 0.1, w: 0.5, h: 0.333 } })).toEqual({ width: 1000, height: 333 });
  });
});
