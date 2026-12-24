// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { act } from "react";
import { __setInvoke, fromWireProject } from "../../backend";
import type { WireProject } from "../../contract";
import { useEditor } from "../../store/editor";
import { useApp } from "../../store/app";
import { Preview } from "./Preview";
import { newAnnotation } from "../../lib/annotations";
import { contentToCanvas } from "../../lib/render";
import type { Annotation } from "../../types";
import { render, type Rendered } from "../../test/render";

const here = dirname(fileURLToPath(import.meta.url));
const wire = JSON.parse(readFileSync(join(here, "../../__fixtures__/project.v1.json"), "utf8")) as WireProject;

let r: Rendered;
const st = () => useEditor.getState();

// happy-dom has no 2D canvas: every drawing call is a no-op.
const ctx: unknown = new Proxy({} as Record<string, unknown>, {
  get: (t, k: string) =>
    k in t ? t[k] : k === "measureText" ? () => ({ width: 0 }) : k === "createLinearGradient" ? () => ({ addColorStop() {} }) : k === "getImageData" ? () => ({ data: [0, 0, 0, 255] }) : () => {},
  set: (t, k: string, v) => ((t[k] = v), true),
});
HTMLCanvasElement.prototype.getContext = (() => ctx) as unknown as HTMLCanvasElement["getContext"];

beforeEach(() => {
  const p = fromWireProject(structuredClone(wire), "x");
  useEditor.setState({ path: "x", project: p, savedProject: p, past: [], future: [], selection: null, tool: null, eyedropper: false, shapeDraft: null, playhead: 500 });
});
afterEach(() => r?.unmount());

describe("Preview", () => {
  it("does not move the selected zoom when a shape is dragged out", async () => {
    r = await render(<Preview aspect="16:9" engine={null} />);
    const canvas = r.container.querySelector("canvas")!;
    canvas.getBoundingClientRect = () => ({ left: 0, top: 0, width: 1600, height: 900 }) as DOMRect;
    const zoom = st().project!.zoomSegments[0];
    act(() => {
      st().select({ kind: "zoom", id: zoom.id });
      useEditor.setState({ shapeDraft: { shape: "rect", motion: "", text: "" } });
    });
    const send = (type: string, x: number, y: number) => canvas.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y, pointerId: 1, button: 0 }));
    await act(async () => {
      send("pointerdown", 200, 200);
      send("pointerup", 700, 500);
      await Promise.resolve(); // the browser runs microtasks before it dispatches click
      canvas.dispatchEvent(new MouseEvent("click", { bubbles: true, clientX: 700, clientY: 500 }));
    });
    const now = st().project!.zoomSegments[0];
    expect([now.cx, now.cy]).toEqual([zoom.cx, zoom.cy]);
  });
});

describe("Preview with the person finder", () => {
  afterEach(() => __setInvoke(null));

  it("asks for a mask of the camera frame, once for the frame on screen", async () => {
    const asked: string[] = [];
    __setInvoke((cmd) => {
      if (cmd === "person_mask") asked.push(cmd);
      return new Promise(() => {});
    });
    const p = structuredClone(st().project!);
    p.style.webcam = { ...p.style.webcam, enabled: true, findPerson: true };
    p.media.webcam = { file: "webcam.mp4", url: "asset://cam" } as never;
    useEditor.setState({ project: p });
    const cam = { currentTime: 1, videoWidth: 1280, videoHeight: 720 } as HTMLVideoElement;
    const engine = { frame: () => null, webcamFrame: () => cam, onFrame: () => () => {}, error: null } as never;
    r = await render(<Preview aspect="16:9" engine={engine} />);
    await act(async () => {
      useEditor.setState({ playhead: 501 });
      await new Promise((done) => setTimeout(done, 50));
    });
    expect(asked.length).toBe(1);
  });
});

describe("Preview when the person finder fails", () => {
  afterEach(() => __setInvoke(null));

  it("tells the user once, with a way forward", async () => {
    __setInvoke(async <T,>(cmd: string): Promise<T> => {
      if (cmd === "person_mask") throw new Error("model failed");
      return null as T;
    });
    const p = structuredClone(st().project!);
    p.style.webcam = { ...p.style.webcam, enabled: true, findPerson: true };
    p.media.webcam = { file: "webcam.mp4", url: "asset://cam" } as never;
    useEditor.setState({ project: p });
    const getContext = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = (() => new Proxy({}, { get: (_t, k) => (k === "getImageData" ? () => ({ data: new Uint8ClampedArray(256 * 144 * 4) }) : () => ({ addColorStop() {}, width: 0 })) })) as never;
    const before = useApp.getState().toasts.length;
    const cam = { currentTime: 1, videoWidth: 1280, videoHeight: 720 } as HTMLVideoElement;
    const engine = { frame: () => null, webcamFrame: () => cam, onFrame: () => () => {}, error: null } as never;
    try {
      r = await render(<Preview aspect="16:9" engine={engine} />);
      await act(async () => {
        useEditor.setState({ playhead: 502 });
        await new Promise((done) => setTimeout(done, 60));
      });
    } finally {
      HTMLCanvasElement.prototype.getContext = getContext;
    }
    const added = useApp.getState().toasts.slice(before);
    expect(added).toHaveLength(1);
    expect(JSON.stringify(added[0])).toContain("turn the switch off and on");
    expect(st().personFailed).toBe(true);
    expect(JSON.stringify(added[0])).toContain("stopped working");
    // Switching off starts over, so switching on again tries afresh.
    await act(async () => {
      const next = structuredClone(st().project!);
      next.style.webcam.findPerson = false;
      useEditor.setState({ project: next });
    });
    expect(st().personFailed).toBe(false);
  });
});

describe("Preview when the person finder fails after working", () => {
  afterEach(() => __setInvoke(null));

  it("drops the old mask and shows the normal bubble", async () => {
    let asked = 0;
    __setInvoke(async <T,>(cmd: string): Promise<T> => {
      if (cmd !== "person_mask") return null as T;
      if (++asked > 1) throw new Error("model failed");
      return new Uint8Array(256 * 144) as T;
    });
    const p = structuredClone(st().project!);
    p.style.webcam = { ...p.style.webcam, enabled: true, findPerson: true, shape: "circle", position: "bottom-right", background: { ...p.style.webcam.background, kind: "none" } };
    p.media.webcam = { file: "webcam.mp4", url: "asset://cam" } as never;
    useEditor.setState({ project: p });
    const calls: string[] = [];
    const getContext = HTMLCanvasElement.prototype.getContext;
    const ctx = new Proxy({} as Record<string, unknown>, {
      get: (t, k: string) => {
        if (k in t) return t[k];
        if (k === "getImageData" || k === "createImageData") return () => (calls.push(k), { data: new Uint8ClampedArray(256 * 144 * 4) });
        return () => (calls.push(k), { addColorStop() {}, width: 0 });
      },
    });
    HTMLCanvasElement.prototype.getContext = (() => ctx) as never;
    const cam = { currentTime: 1, videoWidth: 1280, videoHeight: 720 } as HTMLVideoElement;
    const engine = { frame: () => null, webcamFrame: () => cam, onFrame: () => () => {}, error: null } as never;
    const step = (playhead: number) =>
      act(async () => {
        useEditor.setState({ playhead });
        await new Promise((done) => setTimeout(done, 60));
      });
    try {
      r = await render(<Preview aspect="16:9" engine={engine} />);
      await step(500);
      cam.currentTime = 2;
      await step(900);
      calls.length = 0;
      await step(1300);
    } finally {
      HTMLCanvasElement.prototype.getContext = getContext;
    }
    expect(asked).toBe(2);
    // Cutting a person out reads the camera pixels back; the normal bubble does not.
    expect(calls).toContain("drawImage");
    expect(calls).not.toContain("getImageData");
  });
});

describe("Preview with a crop", () => {
  const crop = { x: 0.25, y: 0.25, w: 0.5, h: 0.5 };
  const W = 1600;
  const H = 900;

  const setup = async (over: Partial<Annotation>, c = crop) => {
    const a = newAnnotation("rect", "n1", 0, 3000, { x: 0.6, y: 0.4 }, { x: 0.9, y: 0.6 }, over);
    useEditor.setState({ project: { ...st().project!, crop: c, annotations: [a], zoomSegments: [] } });
    r = await render(<Preview aspect="16:9" engine={null} />);
    const canvas = r.container.querySelector("canvas")!;
    canvas.getBoundingClientRect = () => ({ left: 0, top: 0, width: W, height: H }) as DOMRect;
    const at = (x: number, y: number) => contentToCanvas(x, y, W, H, st().project!, st().playhead);
    const send = (type: string, p: { x: number; y: number }) =>
      act(async () => {
        canvas.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, clientX: p.x, clientY: p.y, pointerId: 1, button: 0 }));
      });
    return { at, send };
  };

  it("resizes a shape by a handle that lies outside the crop", async () => {
    const { at, send } = await setup({});
    await send("pointerdown", at(0.9, 0.5));
    await send("pointermove", at(0.85, 0.5));
    await send("pointerup", at(0.85, 0.5));
    expect(st().project!.annotations[0].w).toBeCloseTo(0.25, 9);
  });

  it("does not let the backdrop grab a shape at the crop edge", async () => {
    // The shape reaches the right edge of the crop but stops well short of the canvas edge.
    const { send } = await setup({ x: 0.7, w: 0.06, x2: 0.76 });
    await send("pointerdown", { x: W - 1, y: H / 2 });
    expect(st().selection).toBeNull();
  });

  it("scales the pick tolerance with the crop", async () => {
    const small = { x: 0.4, y: 0.4, w: 0.1, h: 0.1 };
    const { at, send } = await setup({ x: 0.42, y: 0.42, w: 0.02, h: 0.02, x2: 0.44, y2: 0.44 }, small);
    await send("pointerdown", at(0.45, 0.43));
    expect(st().selection).toBeNull();
  });

  // A tenth-size crop: shapes there are smaller than the full-frame minimum size.
  const tiny = { x: 0.4, y: 0.4, w: 0.1, h: 0.1 };
  const flat = { x: 0.42, y: 0.42, w: 0.02, h: 0.008, x2: 0.44, y2: 0.428 };

  it("keeps a small shape small when a handle is dragged", async () => {
    const { at, send } = await setup(flat, tiny);
    await send("pointerdown", at(0.43, 0.428));
    await send("pointermove", at(0.43, 0.429));
    await send("pointerup", at(0.43, 0.429));
    expect(st().project!.annotations[0].h).toBeCloseTo(0.009, 9);
  });

  it("keeps a small shape small when resized from the keyboard", async () => {
    await setup(flat, tiny);
    await act(async () => st().select({ kind: "annotation", id: "n1" }));
    const group = r.container.querySelector(".annot-sel")!;
    await act(async () => {
      group.dispatchEvent(new KeyboardEvent("keydown", { bubbles: true, cancelable: true, key: "ArrowUp", altKey: true }));
    });
    expect(st().project!.annotations[0].h).toBeCloseTo(0.003, 9);
  });

  it("adds a clicked annotation inside the crop", () => {
    useEditor.setState({ project: { ...st().project!, crop, annotations: [] } });
    act(() => void st().addAnnotation("rect", { x: 0.75, y: 0.75 }, { x: 0.75, y: 0.75 }));
    const a = st().project!.annotations[0];
    expect(a.x + a.w).toBeCloseTo(0.75, 9);
    expect(a.y + a.h).toBeCloseTo(0.75, 9);
  });
});
