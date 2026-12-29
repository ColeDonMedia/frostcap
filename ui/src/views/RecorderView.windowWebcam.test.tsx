// @vitest-environment happy-dom
// Picking an open window as the webcam: choices, gone state, never swapping in a camera.
import { afterEach, describe, expect, it } from "vitest";
import { act } from "react";
import { __setInvoke } from "../backend";
import { useApp } from "../store/app";
import { useRecording } from "../store/recording";
import RecorderView from "./RecorderView";
import { flush, render, type Rendered } from "../test/render";

const win = (hwnd: number, pid: number, title: string, processName: string) => ({ hwnd, pid, title, processName, bounds: { x: 0, y: 0, width: 640, height: 480 } });
const WINDOWS = [win(11, 100, "Pip the fox", "Avatar.exe"), win(12, 100, "Pip settings", "Avatar.exe"), win(13, 200, "Meeting notes", "Notes.exe")];
const LIST = {
  monitors: [],
  windows: WINDOWS,
  sources: WINDOWS.map((w) => ({ id: `window:${w.hwnd}`, kind: "window", name: w.title, width: 640, height: 480, source: { kind: "window", hwnd: w.hwnd, pid: w.pid } })),
};
const CAMS = [{ id: "cam-1", name: "Built-in Camera" }];

let r: Rendered | null = null;
let calls: { cmd: string; args: Record<string, unknown> }[] = [];

async function open(settings: { camera?: string | null; captureTitles?: boolean }, cameras: unknown[] = CAMS, list: unknown = LIST) {
  calls = [];
  __setInvoke(async (cmd, args = {}) => {
    calls.push({ cmd, args });
    if (cmd === "list_sources") return (typeof list === "function" ? list() : list) as never;
    if (cmd === "pick_region") return { monitorId: "m", rect: { x: 0, y: 0, width: 4, height: 4 }, screenRect: { x: 0, y: 0, width: 4, height: 4 } } as never;
    if (cmd === "list_cameras") return (Array.isArray(cameras) ? [...cameras] : cameras) as never;
    if (cmd === "list_recent_projects") return [] as never;
    if (cmd === "start_recording") return { projectDir: "C:\\v\\x.frostcap" } as never;
    return null as never;
  });
  useApp.setState({ view: "recorder", projectPath: null, settings: { ...useApp.getState().settings, webcam: true, camera: null, captureTitles: false, countdown: false, ...settings } });
  r = await render(<RecorderView />);
  await flush(20);
}
afterEach(() => {
  r?.unmount();
  r = null;
  __setInvoke(null);
  useRecording.setState({ phase: "idle" });
});

const panel = () => r!.container.querySelector(".panel")!;
const select = () => [...panel().querySelectorAll("select")].find((s) => s.closest(".field")!.querySelector("label")!.textContent === "Camera or window")!;
const labels = () => [...select().options].map((o) => o.textContent);
const choose = (value: string) =>
  act(async () => {
    const s = select();
    s.value = value;
    s.dispatchEvent(new Event("change", { bubbles: true }));
  });

describe("window as webcam", () => {
  it("offers open windows after the cameras, by app name while titles are off", async () => {
    await open({});
    expect(labels()).toEqual(["Built-in Camera", "Window: Avatar.exe", "Window: Avatar.exe (2)", "Window: Notes.exe"]);
    expect(select().value).toBe("cam-1");
    expect(select().textContent).not.toContain("Pip");
  });

  it("names windows by title when window titles are recorded", async () => {
    await open({ captureTitles: true });
    expect(labels()).toContain("Window: Pip the fox");
  });

  it("saves the window with its process id and suggests the green screen", async () => {
    await open({});
    expect(panel().textContent).not.toContain("flat background");
    await choose("window:11:100");
    expect(useApp.getState().settings.camera).toBe("window:11:100");
    expect(panel().textContent).toContain("flat background");
    expect(panel().textContent).toContain("green screen");
  });

  it.each(["window:11:100", "window:99:100"])("reads the help line under the picker out with it (%s)", async (saved) => {
    await open({ camera: saved });
    const id = select().getAttribute("aria-describedby");
    expect(id && document.getElementById(id)?.textContent).toMatch(/flat background|closed or minimised/);
  });

  it("never picks a window by itself when there is no camera", async () => {
    await open({}, []);
    expect(select().value).toBe("");
    expect(labels()[0]).toBe("Choose a window");
    expect(labels()).toHaveLength(4);
    expect(useApp.getState().settings.camera).toBeNull();
  });

  it.each(["window:99:100", "window:11:555"])("a window that is gone (%s) is never swapped for a camera", async (saved) => {
    await open({ camera: saved });
    expect(select().value).toBe(saved);
    expect(select().selectedOptions[0].textContent).toBe("Window not available");
    expect(panel().textContent).toContain("closed or minimised");
    expect(panel().textContent).toContain("reopened app has a new window: pick it again");
    expect(useApp.getState().settings.camera).toBe(saved);
    await act(async () => useRecording.getState().start(LIST_SOURCE));
    expect(calls.find((c) => c.cmd === "start_recording")!.args.webcam).toBe(saved);
  });

  it("records the first camera when it is shown but was never picked", async () => {
    await open({});
    expect(select().value).toBe("cam-1");
    await act(async () => useRecording.getState().start(LIST_SOURCE));
    // That camera's own id, so a list that changed since cannot swap in another one.
    expect(calls.find((c) => c.cmd === "start_recording")!.args.webcam).toBe("cam-1");
  });

  const sent = async () => {
    await act(async () => useRecording.getState().start(LIST_SOURCE));
    return calls.filter((c) => c.cmd === "start_recording").at(-1)!.args.webcam;
  };

  // Built inside the test: a promise rejected at collection time is unhandled.
  it.each([
    ["no camera", () => []],
    ["a list that fails", () => Promise.reject(new Error("old backend"))],
    ["a list still loading", () => new Promise(() => {})],
  ])("records no camera when none is shown (%s)", async (_, cameras) => {
    await open({}, cameras() as unknown[]);
    expect(await sent()).toBeNull();
    expect(panel().textContent).toContain("No webcam will be recorded");
  });

  it("lists cameras again on focus, so a plugged-in camera is shown before it is recorded", async () => {
    const cameras: unknown[] = [];
    await open({}, cameras);
    cameras.splice(0, cameras.length, ...CAMS);
    await act(async () => void window.dispatchEvent(new Event("focus")));
    await flush(20);
    expect(select().value).toBe("cam-1");
    expect(await sent()).toBe("cam-1");
  });

  it("sends the camera that was shown after leaving the screen, even if the list has changed", async () => {
    const cameras: unknown[] = [...CAMS];
    await open({}, cameras);
    r!.unmount();
    r = null;
    cameras.splice(0, cameras.length, { id: "cam-2", name: "Other Camera" });
    expect(await sent()).toBe("cam-1");
  });

  it("lists cameras again when the webcam is switched back on", async () => {
    const cameras: unknown[] = [...CAMS];
    await open({}, cameras);
    const webcam = (on: boolean) => act(async () => useApp.setState({ settings: { ...useApp.getState().settings, webcam: on } }));
    await webcam(false);
    cameras.splice(0, cameras.length, { id: "cam-2", name: "Other Camera" });
    await webcam(true);
    await flush(20);
    expect(select().value).toBe("cam-2");
  });

  it("does not call a saved camera gone when the list could not be read", async () => {
    await open({ camera: "cam-1" }, Promise.reject(new Error("old backend")) as never);
    expect(panel().textContent).not.toContain("not connected");
  });

  it("keeps the picker when the list fails, so a window can still be chosen", async () => {
    await open({ camera: "cam-1" }, Promise.reject(new Error("old backend")) as never);
    expect(select().value).toBe("cam-1");
    expect(select().selectedOptions[0].textContent).toBe("Saved camera");
    await choose("window:11:100");
    expect(useApp.getState().settings.camera).toBe("window:11:100");
  });

  it("says what to do about a camera that is not connected", async () => {
    await open({ camera: "cam-gone" });
    const id = select().getAttribute("aria-describedby");
    expect(id && document.getElementById(id)?.textContent).toMatch(/no webcam will be recorded/);
  });

  it("does not call a saved window gone before the windows are listed", async () => {
    await open({ camera: "window:11:100" }, CAMS, new Promise(() => {}));
    expect(panel().textContent).not.toContain("closed or minimised");
  });

  it("lists windows again when Frostcap regains focus, except while recording", async () => {
    await open({});
    const listings = () => calls.filter((c) => c.cmd === "list_sources").length;
    const before = listings();
    await act(async () => void window.dispatchEvent(new Event("focus")));
    expect(listings()).toBe(before + 1);
    await act(async () => useRecording.setState({ phase: "recording" }));
    await act(async () => void window.dispatchEvent(new Event("focus")));
    expect(listings()).toBe(before + 1);
  });

  const cards = () => [...r!.container.querySelectorAll<HTMLButtonElement>(".srccard")];
  const chosen = () => cards().find((c) => c.getAttribute("aria-checked") === "true")?.textContent ?? null;
  const refocus = async () => {
    await act(async () => void window.dispatchEvent(new Event("focus")));
    await flush(20);
  };

  it("keeps the picked source across a focus refresh, a region too", async () => {
    await open({});
    await act(async () => cards()[1].click());
    const picked = chosen();
    await refocus();
    expect(chosen()).toBe(picked);
    const region = [...r!.container.querySelectorAll("button")].find((b) => b.textContent!.includes("Select region"))!;
    await act(async () => region.click());
    expect(chosen()).toContain("Region");
    await refocus();
    expect(chosen()).toContain("Region");
  });

  it("never swaps a vanished source for a display on focus", async () => {
    const screen = { id: "display:1", kind: "display", name: "Screen 1", width: 640, height: 480, source: { kind: "monitor", id: "1" } };
    let sources = [screen, ...LIST.sources];
    await open({}, CAMS, () => ({ ...LIST, sources }));
    await act(async () => cards().find((c) => c.textContent!.includes("Meeting notes"))!.click());
    sources = [screen];
    await refocus();
    expect(chosen()).toBeNull();
  });

  it("an unplugged camera is not shown as another camera", async () => {
    await open({ camera: "cam-gone" });
    expect(select().selectedOptions[0].textContent).toBe("Camera not connected");
  });
});

const LIST_SOURCE = { id: "display:x", kind: "display" as const, name: "", width: 1, height: 1, wire: { kind: "monitor" as const, id: "x" } };
