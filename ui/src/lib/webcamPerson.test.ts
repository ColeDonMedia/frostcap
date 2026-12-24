// @vitest-environment happy-dom
import { beforeAll, describe, expect, it } from "vitest";
import { drawWebcam } from "./overlay";
import { defaultStyle } from "./presets";
import type { WebcamStyle } from "../types";

function fakeCtx() {
  const calls: { name: string; args: unknown[] }[] = [];
  const state: Record<string, unknown> = {};
  const ctx = new Proxy(state, {
    get(t, k: string) {
      if (k in t) return t[k];
      if (k === "createLinearGradient") return () => ({ addColorStop() {} });
      if (k === "getImageData") return () => ({ data: new Uint8ClampedArray(4) });
      return (...args: unknown[]) => void calls.push({ name: k, args });
    },
    set(t, k: string, v) {
      t[k] = v;
      calls.push({ name: `set:${k}`, args: [v] });
      return true;
    },
  }) as unknown as CanvasRenderingContext2D;
  return { ctx, calls, names: () => calls.map((c) => c.name) };
}

beforeAll(() => {
  const scratch = fakeCtx().ctx;
  HTMLCanvasElement.prototype.getContext = (() => scratch) as unknown as HTMLCanvasElement["getContext"];
});

const cam = { width: 1280, height: 720 } as unknown as CanvasImageSource;
const mask = { width: 256, height: 144 } as unknown as CanvasImageSource;
const base = () => defaultStyle().webcam;
const bg = (over: Partial<WebcamStyle["background"]>): WebcamStyle["background"] => ({ ...base().background, ...over });
const style = (over: Partial<WebcamStyle>): WebcamStyle => ({ ...base(), enabled: true, shape: "circle", borderWidth: 4, shadow: 0.5, ...over });
const draw = (w: WebcamStyle, person: CanvasImageSource | null) => {
  const c = fakeCtx();
  drawWebcam(c.ctx, 1920, 1080, w, cam, { person });
  return c;
};

describe("drawWebcam with the person finder", () => {
  it("a cutout has no bubble, fill, shadow or border around the person", () => {
    const c = draw(style({ findPerson: true, background: bg({ kind: "none" }) }), mask);
    const names = c.names();
    for (const n of ["arc", "fill", "stroke", "set:shadowBlur"]) expect(names).not.toContain(n);
    expect(names).toContain("drawImage");
  });

  it("keeps the bubble when something shows behind the person", () => {
    const names = draw(style({ findPerson: true, background: bg({ kind: "color", color: "#00ff00" }) }), mask).names();
    expect(names).toContain("arc");
    expect(names).toContain("fillRect");
    expect(names).toContain("stroke");
  });

  it("is a cutout when Picture is chosen but there is no picture, as in the export", () => {
    const names = draw(style({ findPerson: true, background: bg({ kind: "image", image: undefined }) }), mask).names();
    for (const n of ["arc", "fill", "stroke", "set:shadowBlur"]) expect(names).not.toContain(n);
  });

  it("draws the normal bubble until the first mask arrives", () => {
    const names = draw(style({ findPerson: true, background: bg({ kind: "none" }) }), null).names();
    expect(names).toContain("arc");
    expect(names).toContain("stroke");
  });

  it("blurs in colour and mirrored behind a person", () => {
    const c = draw(style({ findPerson: true, mirror: true, background: bg({ kind: "blur", blur: 0.5 }) }), mask);
    const filter = c.calls.find((x) => x.name === "set:filter" && String(x.args[0]).startsWith("blur("))!;
    expect(String(filter.args[0])).not.toContain("saturate(0.6)");
    expect(c.names().indexOf("scale")).toBeLessThan(c.calls.indexOf(filter) + 3);
  });

  it("the person finder overrides the green screen", () => {
    const key = { ...defaultStyle().webcam.chromaKey, enabled: true };
    const names = draw(style({ findPerson: true, chromaKey: key, background: bg({ kind: "color", color: "#00ff00" }) }), null).names();
    expect(names).not.toContain("fillRect");
  });
});
