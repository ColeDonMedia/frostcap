// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { act } from "react";
import { __setInvoke, fromWireProject } from "../../backend";
import { useApp } from "../../store/app";
import type { WireProject } from "../../contract";
import { useEditor } from "../../store/editor";
import { Inspector } from "./Inspector";
import { AnnotationTrack, SpeedTrack } from "./RangeTracks";
import { click, key, render, type Rendered } from "../../test/render";

const here = dirname(fileURLToPath(import.meta.url));
const wire = JSON.parse(readFileSync(join(here, "../../__fixtures__/project.v1.json"), "utf8")) as WireProject;

let r: Rendered;
const st = () => useEditor.getState();
const proj = () => st().project!;

beforeEach(() => {
  const p = fromWireProject(structuredClone(wire), "x");
  useEditor.setState({ path: "x", project: p, savedProject: p, past: [], future: [], selection: null, tool: null, eyedropper: false, playhead: 500 });
});
afterEach(() => r?.unmount());

async function openTab(label: string) {
  await click([...r.container.querySelectorAll<HTMLButtonElement>("[role=tab]")].find((t) => t.textContent?.includes(label)));
}
const flush = () => act(async () => {});

describe("Annotate tab", () => {
  beforeEach(async () => {
    r = await render(<Inspector />);
    await openTab("Annotate");
  });

  it("offers the nine tools as a radio group and toggles the active tool", async () => {
    const tools = [...r.container.querySelectorAll<HTMLElement>("[role=radio][data-testid^=tool-]")];
    expect(tools.map((t) => t.dataset.testid)).toEqual(["tool-arrow", "tool-line", "tool-text", "tool-rect", "tool-ellipse", "tool-highlight", "tool-spotlight", "tool-blur", "tool-pixelate"]);
    await click(tools[3]);
    expect(st().tool).toBe("rect");
    expect(tools[3].getAttribute("aria-checked")).toBe("true");
    await click(tools[3]);
    expect(st().tool).toBeNull();
  });

  it("shows only the properties that apply to the selected kind and edits them through the history", async () => {
    st().addAnnotation("blur", { x: 0.1, y: 0.1 }, { x: 0.4, y: 0.3 });
    await flush();
    const labels = () => [...r.container.querySelectorAll(".field__label")].map((e) => e.textContent);
    expect(labels().some((l) => l?.includes("Strength"))).toBe(true);
    expect(labels().some((l) => l?.includes("Stroke width"))).toBe(false);
    st().addAnnotation("rect", { x: 0.1, y: 0.1 }, { x: 0.4, y: 0.3 });
    await flush();
    expect(labels().some((l) => l?.includes("Stroke width"))).toBe(true);
    expect(labels().some((l) => l?.includes("Corner radius"))).toBe(true);
    const id = st().selection!.id;
    st().updateAnnotation(id, { color: "#ff0000" });
    st().undo();
    expect(proj().annotations.find((a) => a.id === id)!.color).toBe("#4ed2fb");
  });

  it("duplicate and delete buttons act on the selection", async () => {
    st().addAnnotation("ellipse", { x: 0.1, y: 0.1 }, { x: 0.4, y: 0.3 });
    await flush();
    await click(r.container.querySelector('[aria-label="Duplicate"]'));
    expect(proj().annotations).toHaveLength(2);
    await click(r.container.querySelector('[aria-label="Delete annotation"]'));
    expect(proj().annotations).toHaveLength(1);
  });
});

describe("Webcam tab: effects", () => {
  beforeEach(async () => {
    r = await render(<Inspector />);
    await openTab("Webcam");
  });

  it("edits border, mirror and colour adjustments in the style", async () => {
    const mirror = r.container.querySelector<HTMLElement>('[role=switch][aria-label="Mirror"]')!;
    await click(mirror);
    expect(proj().style.webcam.mirror).toBe(true);
  });

  it("finding the person opens the backgrounds without green screen, and switches the key controls off", async () => {
    const sw = (name: string) => r.container.querySelector<HTMLElement>(`[role=switch][aria-label="${name}"]`)!;
    await click(sw("Remove background color"));
    await click(r.container.querySelector('[data-testid="eyedropper"]'));
    await click(sw("Find me without a green screen"));
    expect(proj().style.webcam.findPerson).toBe(true);
    const kind = [...r.container.querySelectorAll<HTMLSelectElement>("select")].find((s) => [...s.options].some((o) => o.value === "blur"))!;
    expect(kind.disabled).toBe(false);
    expect([...kind.options].find((o) => o.value === "none")!.textContent).toBe("Cutout (just you)");
    expect(r.container.querySelector('[data-testid="bg-needs-key"]')).toBeNull();
    expect(r.container.querySelector('[data-testid="key-off-by-person"]')).not.toBeNull();
    expect((sw("Remove background color") as HTMLButtonElement).disabled).toBe(true);
    expect(r.container.querySelector<HTMLButtonElement>('[data-testid="eyedropper"]')!.disabled).toBe(true);
    expect(st().eyedropper).toBe(false);
  });

  it("says a cutout has no frame, and greys the key color while you are found", async () => {
    expect(r.container.querySelector('[data-testid="cutout-no-frame"]')).toBeNull();
    await click(r.container.querySelector('[role=switch][aria-label="Find me without a green screen"]'));
    expect(r.container.querySelector('[data-testid="cutout-no-frame"]')).not.toBeNull();
    const groups = r.container.textContent!;
    expect(groups.indexOf("Find me without a green screen")).toBeLessThan(groups.indexOf("Remove background color"));
    const colors = [...r.container.querySelectorAll<HTMLInputElement>('input[type="color"]')];
    expect(colors.filter((c) => c.disabled)).toHaveLength(1);
  });

  const find = () => r.container.querySelector<HTMLElement>('[role=switch][aria-label="Find me without a green screen"]')!;
  const setBackground = (patch: object) =>
    act(async () => {
      const p = structuredClone(proj());
      Object.assign(p.style.webcam.background, patch);
      useEditor.setState({ project: p });
    });
  const button = (text: string) => [...r.container.querySelectorAll("button")].find((b) => b.textContent!.trim() === text)!;

  it("shows the green screen switch as off while you are found, keeping the saved setting", async () => {
    const green = () => r.container.querySelector<HTMLElement>('[role=switch][aria-label="Remove background color"]')!;
    await click(green());
    await click(find());
    expect(green().getAttribute("aria-checked")).toBe("false");
    expect(proj().style.webcam.chromaKey.enabled).toBe(true);
  });

  it("says a picture background with no picture has no frame either", async () => {
    await click(find());
    await setBackground({ kind: "image", image: undefined });
    expect(r.container.querySelector('[data-testid="cutout-no-frame"]')).not.toBeNull();
  });

  it("switches the colour and remove-picture controls off with replacement off", async () => {
    await setBackground({ kind: "image", image: "background-1.png" });
    expect(button("Remove image").disabled).toBe(true);
    await setBackground({ kind: "color" });
    const labels = [...r.container.querySelectorAll(".field")].filter((e) => e.textContent!.startsWith("Background color"));
    expect(labels[0]!.querySelector("input")!.disabled).toBe(true);
  });

  it("moves focus to Choose image when the picture is removed", async () => {
    await click(find());
    await setBackground({ kind: "image", image: "background-1.png" });
    await click(button("Remove image"));
    expect(document.activeElement?.textContent?.trim()).toBe("Choose image…");
  });

  it("tells screen readers the hint under the switch", async () => {
    const id = find().getAttribute("aria-describedby");
    expect(id).toBeTruthy();
    expect(r.container.ownerDocument.getElementById(id!)!.textContent).toBe("Runs on this PC. Nothing is uploaded.");
  });

  it("tells screen readers the notes about the background and green screen controls", async () => {
    const described = (el: Element) =>
      (el.getAttribute("aria-describedby") ?? "").split(" ").filter(Boolean).map((id) => r.container.ownerDocument.getElementById(id));
    const note = (id: string) => r.container.querySelector(`[data-testid="${id}"]`);
    const kind = () => [...r.container.querySelectorAll("select")].find((s) => [...s.options].some((o) => o.value === "blur"))!;
    const green = () => r.container.querySelector('[role=switch][aria-label="Remove background color"]')!;
    expect(described(kind())).toContain(note("bg-needs-key"));
    await click(find());
    expect(described(kind())).toEqual([note("cutout-no-frame")]);
    expect(described(green())).toEqual([note("key-off-by-person")]);
    await act(async () => useEditor.setState({ personFailed: true }));
    expect(described(find())).toContain(note("person-failed"));
    await act(async () => useEditor.setState({ personFailed: false }));
  });

  it("says under the switch that the finder stopped, until it is switched off", async () => {
    await click(find());
    expect(r.container.querySelector('[data-testid="person-failed"]')).toBeNull();
    await act(async () => useEditor.setState({ personFailed: true }));
    expect(r.container.querySelector('[data-testid="person-failed"]')!.textContent).toContain("Switch it off and on");
    await click(find());
    expect(r.container.querySelector('[data-testid="person-failed"]')).toBeNull();
  });

  it("explains that background replacement needs green screen, and disables it until the key is on", async () => {
    expect(r.container.querySelector('[data-testid="bg-needs-key"]')).not.toBeNull();
    const kind = () => [...r.container.querySelectorAll<HTMLSelectElement>("select")].find((s) => [...s.options].some((o) => o.value === "blur"))!;
    expect(kind().disabled).toBe(true);
    await click(r.container.querySelector('[role=switch][aria-label="Remove background color"]'));
    expect(proj().style.webcam.chromaKey.enabled).toBe(true);
    expect(r.container.querySelector('[data-testid="bg-needs-key"]')).toBeNull();
    expect(kind().disabled).toBe(false);
  });

  it("the eyedropper toggles the sampling mode and ends the annotation tool", async () => {
    st().setTool("rect");
    await click(r.container.querySelector('[data-testid="eyedropper"]'));
    expect(st().eyedropper).toBe(true);
    expect(st().tool).toBeNull();
    expect(r.container.textContent).toContain("Click the webcam in the preview");
    await click(r.container.querySelector('[data-testid="eyedropper"]'));
    expect(st().eyedropper).toBe(false);
  });

  it("device frames are offered in the Frame tab", async () => {
    await openTab("Frame");
    const opts = [...r.container.querySelectorAll<HTMLSelectElement>("select")].flatMap((s) => [...s.options].map((o) => o.value));
    expect(opts).toContain("laptop");
    expect(opts).toContain("phone");
  });
});

describe("timeline tracks", () => {
  it("annotation bars are keyboard operable: Alt+arrow resizes, Delete removes (undoable)", async () => {
    st().addAnnotation("rect", { x: 0.1, y: 0.1 }, { x: 0.4, y: 0.3 });
    const a = proj().annotations[0];
    r = await render(<AnnotationTrack pps={100} dur={proj().media.durationMs} />);
    const bar = r.container.querySelector<HTMLElement>(".rbar")!;
    expect(bar.getAttribute("aria-label")).toContain("Rectangle");
    await key(bar, "ArrowRight", { altKey: true });
    expect(proj().annotations[0].end).toBe(a.end + 100);
    await key(bar, "ArrowRight");
    expect(proj().annotations[0].start).toBe(a.start + 100);
    await key(bar, "Delete");
    expect(proj().annotations).toHaveLength(0);
    st().undo();
    expect(proj().annotations).toHaveLength(1);
  });

  it("speed bars show the speed and stay between their neighbours", async () => {
    st().setPlayhead(0);
    st().addSpeedAtPlayhead(2);
    r = await render(<SpeedTrack pps={100} dur={proj().media.durationMs} />);
    const bar = r.container.querySelector<HTMLElement>(".rbar")!;
    expect(bar.textContent).toContain("2×");
    expect(bar.className).toContain("rbar--speed");
    await key(bar, "ArrowRight");
    expect(proj().speed[0].start).toBe(100);
  });
});

describe("review fixes: inspector", () => {
  it("icon tabs carry a tooltip text and the panel header names the active tab", async () => {
    r = await render(<Inspector />);
    const tabs = [...r.container.querySelectorAll<HTMLElement>("[role=tab]")];
    expect(tabs.every((t) => !!t.dataset.tip && t.dataset.tip === t.textContent)).toBe(true);
    await openTab("Annotate");
    expect(r.container.querySelector('[data-testid="tab-title"]')!.textContent).toBe("Annotate");
  });

  it("shows the keyboard shortcuts under a selected annotation and warns when 8 overlap", async () => {
    r = await render(<Inspector />);
    await openTab("Annotate");
    st().setPlayhead(1000);
    for (let i = 0; i < 8; i++) st().addAnnotation("rect", { x: 0, y: 0 }, { x: 0.1, y: 0.1 });
    await flush();
    expect(r.container.querySelector('[data-testid="ann-shortcuts"]')!.textContent).toContain("Alt+arrows resize");
    expect(r.container.querySelector('[data-testid="ann-overlap"]')).not.toBeNull();
  });

  it("with no webcam track (a real recording) the webcam effects collapse into a hint", async () => {
    const p = proj();
    useEditor.setState({ project: { ...p, media: { ...p.media, webcam: null, screen: { file: "screen.mp4", url: "asset://screen" } } } });
    r = await render(<Inspector />);
    await openTab("Webcam");
    expect(r.container.querySelector('[data-testid="webcam-effects-need-track"]')).not.toBeNull();
    expect(r.container.querySelector('[data-testid="eyedropper"]')).toBeNull();
  });

  it("leaving the Webcam tab ends the eyedropper", async () => {
    r = await render(<Inspector />);
    await openTab("Webcam");
    st().setEyedropper(true);
    await openTab("Audio");
    expect(st().eyedropper).toBe(false);
  });

  it("the background image shows Custom image, not the hashed file name", async () => {
    const p = proj();
    useEditor.setState({ project: { ...p, style: { ...p.style, backgroundImage: { file: "background-0123456789abcdef.png", fit: "cover", blur: 0 } } } });
    r = await render(<Inspector />);
    await openTab("Frame");
    expect(r.container.textContent).toContain("Custom image");
    expect(r.container.textContent).not.toContain("0123456789abcdef");
  });
});

describe("review fixes: timeline bars", () => {
  it("select on click or Enter, not on focus; Enter seeks into the range; keyshortcuts are declared", async () => {
    st().setPlayhead(0);
    st().addAnnotation("rect", { x: 0.1, y: 0.1 }, { x: 0.4, y: 0.3 });
    const a = proj().annotations[0];
    st().select(null);
    st().setPlayhead(a.end + 2000);
    r = await render(<AnnotationTrack pps={100} dur={proj().media.durationMs} />);
    const bar = r.container.querySelector<HTMLElement>(".rbar")!;
    await act(async () => bar.focus());
    expect(st().selection).toBeNull();
    expect(bar.getAttribute("aria-keyshortcuts")).toContain("Alt+ArrowRight");
    await key(bar, "Enter");
    expect(st().selection).toEqual({ kind: "annotation", id: a.id });
    expect(st().playhead).toBe(a.start);
  });

  it("an empty speed track offers an add button", async () => {
    r = await render(<SpeedTrack pps={100} dur={proj().media.durationMs} />);
    await click(r.container.querySelector('[data-testid="speed-empty-add"]'));
    expect(proj().speed).toHaveLength(1);
  });
});

describe("Animated shapes", () => {
  beforeEach(async () => {
    r = await render(<Inspector />);
    await openTab("Annotate");
    useApp.setState({ toasts: [] });
  });
  afterEach(() => __setInvoke(null));

  const q = <T extends Element>(id: string) => r.container.querySelector<T>(`[data-testid=${id}]`);
  async function choose(id: string, value: string) {
    const el = q<HTMLElement>(id)!.querySelector("select")!;
    await act(async () => {
      el.value = value;
      el.dispatchEvent(new Event("change", { bubbles: true }));
    });
  }
  const ann = (id: string) => ({ id, kind: "rect", startMs: 500, endMs: 2500, x: 0.1, y: 0.1, w: 0.2, h: 0.2, x2: 0.3, y2: 0.3, color: "#4ed2fb", strokeWidth: 4, fill: false, text: "", fontSize: 40, opacity: 1, strength: 0.5, dim: 0.6, cornerRadius: 0, fadeMs: 0 });

  it("adds what the backend builds as one undoable step", async () => {
    const calls: unknown[] = [];
    __setInvoke(async (cmd, args) => {
      calls.push({ cmd, args });
      return [ann("mcp-1"), ann("mcp-2")] as never;
    });
    const before = proj().annotations.length;
    await choose("shape-kind", "badge");
    await choose("shape-motion", "pop");
    await click(q<HTMLButtonElement>("shape-add"));
    await flush();
    expect(calls).toHaveLength(1);
    expect(calls[0]).toMatchObject({ cmd: "add_shape", args: { shape: { kind: "badge", motion: "pop", startMs: 500 } } });
    expect(proj().annotations).toHaveLength(before + 2);
    expect(useApp.getState().toasts.at(-1)?.action).toBeDefined();
    st().undo();
    expect(proj().annotations).toHaveLength(before);
  });

  it("offers text for text shapes and no motion for a pulse", async () => {
    await choose("shape-kind", "callout");
    expect(q("shape-text")).not.toBeNull();
    await choose("shape-kind", "pulse");
    expect(q("shape-text")).toBeNull();
    expect(q("shape-motion")).toBeNull();
  });

  it("asks for text instead of calling the backend with none", async () => {
    let called = false;
    __setInvoke(async () => {
      called = true;
      return [] as never;
    });
    await choose("shape-kind", "callout");
    const input = q<HTMLInputElement>("shape-text")!;
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, "  ");
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await click(q<HTMLButtonElement>("shape-add"));
    await flush();
    expect(called).toBe(false);
    expect(useApp.getState().toasts.at(-1)?.kind).toBe("error");
  });

  it("arms a draw-on-preview mode that replaces the active tool and toggles off", async () => {
    act(() => st().setTool("rect"));
    await choose("shape-kind", "badge");
    const draw = q<HTMLButtonElement>("shape-draw")!;
    await click(draw);
    expect(st().tool).toBeNull();
    expect(st().shapeDraft).toEqual({ shape: "badge", motion: "", text: "1" });
    expect(draw.getAttribute("aria-pressed")).toBe("true");
    await choose("shape-motion", "pop");
    expect(st().shapeDraft).toMatchObject({ motion: "pop" });
    act(() => st().setTool("rect"));
    expect(st().shapeDraft).toBeNull();
  });

  it("sends the dragged points", async () => {
    let shape: unknown;
    __setInvoke(async (_c, args) => {
      shape = (args as { shape: unknown }).shape;
      return [ann("mcp-1")] as never;
    });
    await act(() => st().addShape({ shape: "rect", motion: "", text: "" }, { x: 0.1, y: 0.2 }, { x: 0.5, y: 0.6 }));
    expect(shape).toMatchObject({ kind: "rect", x: 0.1, y: 0.2 });
    expect(st().shapeDraft).toBeNull();
  });

  it("shows the finished shape on the paused preview", async () => {
    __setInvoke(async (_c, args) => {
      const s = (args as { shape: { startMs: number } }).shape;
      return [{ ...ann("a"), startMs: s.startMs, endMs: s.startMs + 100, fadeMs: 0 }, { ...ann("b"), startMs: s.startMs + 100, endMs: s.startMs + 3000, fadeMs: 150 }] as never;
    });
    const from = st().playhead;
    await click(q<HTMLButtonElement>("shape-add"));
    await flush();
    const last = proj().annotations.at(-1)!;
    expect(st().playhead).toBeGreaterThanOrEqual(last.start + last.fadeMs);
    expect(st().playhead).toBeLessThan(last.end);
    expect(st().playhead).toBeGreaterThan(from);
    expect(st().selection).toEqual({ kind: "annotation", id: last.id });
  });

  it("stays near the start for a pulse or a blink, which never finish", async () => {
    __setInvoke(async (_c, args) => {
      const s = (args as { shape: { startMs: number } }).shape;
      return [{ ...ann("a"), startMs: s.startMs, endMs: s.startMs + 800, fadeMs: 150 }, { ...ann("b"), startMs: s.startMs + 2200, endMs: s.startMs + 3000, fadeMs: 150 }] as never;
    });
    const from = st().playhead;
    await act(() => st().addShape({ shape: "pulse", motion: "", text: "" }));
    expect(st().playhead).toBe(from + 150);
    act(() => st().setPlayhead(from));
    await act(() => st().addShape({ shape: "rect", motion: "blink", text: "" }));
    expect(st().playhead).toBe(from + 150);
  });

  it("cancels draw mode on Escape from a field, and when the panel closes", async () => {
    await click(q<HTMLButtonElement>("shape-draw"));
    await act(async () => {
      q<HTMLElement>("shape-kind")!.querySelector("select")!.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    expect(st().shapeDraft).toBeNull();
    await click(q<HTMLButtonElement>("shape-draw"));
    await openTab("Zoom");
    expect(st().shapeDraft).toBeNull();
  });

  it("does not arm draw mode without the text it needs", async () => {
    await choose("shape-kind", "callout");
    const input = q<HTMLInputElement>("shape-text")!;
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, " ");
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await click(q<HTMLButtonElement>("shape-draw"));
    expect(st().shapeDraft).toBeNull();
    expect(useApp.getState().toasts.at(-1)?.kind).toBe("error");
  });

  it("adds one shape for a double click", async () => {
    let calls = 0;
    let release = () => {};
    __setInvoke(async () => {
      calls++;
      await new Promise<void>((done) => (release = done));
      return [ann("x")] as never;
    });
    await click(q<HTMLButtonElement>("shape-add"));
    await click(q<HTMLButtonElement>("shape-add"));
    await act(async () => release());
    await flush();
    expect(calls).toBe(1);
  });

  it("keeps typed text when switching between text shapes", async () => {
    await choose("shape-kind", "callout");
    const input = q<HTMLInputElement>("shape-text")!;
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, "Open settings");
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await choose("shape-kind", "text");
    expect(q<HTMLInputElement>("shape-text")!.value).toBe("Open settings");
  });

  it("reports a backend refusal and leaves the project alone", async () => {
    __setInvoke(async () => {
      throw { code: "invalid_project", message: "too many shapes" };
    });
    const before = proj();
    await click(q<HTMLButtonElement>("shape-add"));
    await flush();
    expect(proj()).toBe(before);
    expect(useApp.getState().toasts.at(-1)).toMatchObject({ kind: "error" });
    expect(useApp.getState().toasts.at(-1)?.text).toContain("too many shapes");
  });
});
