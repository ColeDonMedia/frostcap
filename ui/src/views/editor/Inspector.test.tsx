// @vitest-environment happy-dom
import { act } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { fromWireProject } from "../../backend";
import type { WireProject } from "../../contract";
import { useEditor } from "../../store/editor";
import { Inspector } from "./Inspector";
import { click, render, type Rendered } from "../../test/render";

const here = dirname(fileURLToPath(import.meta.url));
const wire = JSON.parse(readFileSync(join(here, "../../__fixtures__/project.v1.json"), "utf8")) as WireProject;

let r: Rendered;
beforeEach(async () => {
  const p = fromWireProject(structuredClone(wire), "x");
  useEditor.setState({ path: "x", project: p, savedProject: p });
  r = await render(<Inspector />);
});
afterEach(() => r.unmount());

async function openTab(label: string) {
  await click([...r.container.querySelectorAll<HTMLButtonElement>("[role=tab]")].find((t) => t.textContent?.includes(label)));
}

describe("Audio tab", () => {
  it("mute maps the track gain to 0 and unmute restores the previous gain", async () => {
    useEditor.getState().setStyle("audio", { systemGain: 1.5 });
    await openTab("Audio");
    const mute = r.container.querySelector<HTMLButtonElement>('[role=switch][aria-label="Mute system audio"]')!;
    expect(mute.getAttribute("aria-checked")).toBe("false");
    await click(mute);
    expect(useEditor.getState().project!.style.audio.systemGain).toBe(0);
    expect(mute.getAttribute("aria-checked")).toBe("true");
    await click(mute);
    expect(useEditor.getState().project!.style.audio.systemGain).toBe(1.5);
  });

  it("gain sliders go up to the backend limit of 400 %", async () => {
    await openTab("Audio");
    const slider = [...r.container.querySelectorAll<HTMLInputElement>("input[type=range]")].find((s) => s.closest(".field")?.textContent?.includes("Microphone"))!;
    expect(slider.max).toBe("4");
  });
});

describe("Cursor tab", () => {
  it("has a smoothing switch; the amount is kept (and disabled) while it is off", async () => {
    await openTab("Cursor");
    const sw = r.container.querySelector<HTMLButtonElement>('[role=switch][aria-label="Smooth cursor motion"]')!;
    expect(sw.getAttribute("aria-checked")).toBe("true");
    await click(sw);
    expect(useEditor.getState().project!.style.cursor.smooth).toBe(false);
    const amount = [...r.container.querySelectorAll<HTMLInputElement>("input[type=range]")].find((s) => s.closest(".field")?.textContent?.includes("Smoothing"))!;
    expect(amount.disabled).toBe(true);
  });
});

describe("Frame tab: Crop", () => {
  const group = () => r.container.querySelector<HTMLElement>('section[aria-label="Crop"]')!;
  const slider = (label: string) => [...group().querySelectorAll("label")].find((l) => l.textContent === label)!.control as HTMLInputElement;
  const reset = () => [...group().querySelectorAll("button")].find((b) => b.textContent?.includes("Reset crop"))!;
  const set = async (el: HTMLInputElement | HTMLSelectElement, v: string) =>
    act(async () => {
      Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), "value")!.set!.call(el, v);
      el.dispatchEvent(new Event(el instanceof HTMLSelectElement ? "change" : "input", { bubbles: true }));
    });
  const pointer = async (el: Element, type: string) =>
    act(async () => {
      el.dispatchEvent(new PointerEvent(type, { bubbles: true }));
    });
  const crop = () => useEditor.getState().project!.crop;
  const steps = () => useEditor.getState().past.length;

  beforeEach(async () => {
    useEditor.setState({ past: [], future: [] });
    await openTab("Frame");
  });

  it("applies a centred aspect preset and Reset removes the crop", async () => {
    const aspect = group().querySelector("select")!;
    expect(aspect.value).toBe("original");
    expect(reset().disabled).toBe(true);
    await set(aspect, "1:1");
    expect(crop()).toEqual({ x: 0.21875, y: 0, w: 0.5625, h: 1 });
    expect(aspect.value).toBe("1:1");
    await click(reset());
    expect(crop()).toBeUndefined();
    expect(steps()).toBe(2);
  });

  it("has four labelled edge sliders; a hand-made crop reads as Custom", async () => {
    await set(slider("Left"), "10");
    await set(slider("Bottom"), "25");
    expect(crop()).toEqual({ x: 0.1, y: 0, w: 0.9, h: 0.75 });
    expect(slider("Top").value).toBe("0");
    expect(slider("Right").value).toBe("0");
    expect(group().querySelector("select")!.value).toBe("custom");
  });

  it("one slider drag is one undo step", async () => {
    const left = slider("Left");
    await pointer(left, "pointerdown");
    await set(left, "5");
    await set(left, "20");
    await set(left, "30");
    await pointer(left, "pointerup");
    expect(crop()!.x).toBe(0.3);
    expect(steps()).toBe(1);
    await act(async () => useEditor.getState().undo());
    expect(crop()).toBeUndefined();
  });
});

describe("Inspector tabs", () => {
  it("every aria-controls points at an element that exists", () => {
    const tabs = [...r.container.querySelectorAll("[role=tab]")];
    expect(tabs.length).toBe(7);
    for (const t of tabs) {
      const id = t.getAttribute("aria-controls");
      if (id) expect(document.getElementById(id), id).not.toBeNull();
    }
  });
});

describe("Frame tab: Crop slider gestures", () => {
  const group = () => r.container.querySelector<HTMLElement>('section[aria-label="Crop"]')!;
  const label = () => [...group().querySelectorAll("label")].find((l) => l.textContent === "Left")!;
  const down = (el: Element) => act(async () => void el.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })));
  const up = (type: string) => act(async () => void window.dispatchEvent(new PointerEvent(type)));
  let begin: ReturnType<typeof vi.fn<() => void>>;
  let end: ReturnType<typeof vi.fn<() => void>>;
  const real = { begin: useEditor.getState().beginGesture, end: useEditor.getState().endGesture };

  beforeEach(async () => {
    begin = vi.fn<() => void>();
    end = vi.fn<() => void>();
    useEditor.setState({ beginGesture: begin, endGesture: end });
    await openTab("Frame");
  });
  afterEach(() => useEditor.setState({ beginGesture: real.begin, endGesture: real.end }));

  it("starts only on the slider itself", async () => {
    await down(label());
    expect(begin).not.toHaveBeenCalled();
    await down(label().control!);
    expect(begin).toHaveBeenCalledTimes(1);
    await up("pointerup");
  });

  it.each(["pointerup", "pointercancel"])("ends on a window %s, once", async (type) => {
    await down(label().control!);
    await up(type);
    await up(type);
    expect(end).toHaveBeenCalledTimes(1);
  });

  it("ends when the panel goes away mid-drag", async () => {
    await down(label().control!);
    await openTab("Audio");
    expect(end).toHaveBeenCalledTimes(1);
  });
});
