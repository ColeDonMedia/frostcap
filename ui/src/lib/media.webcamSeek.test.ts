// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { MediaEngine } from "./media";

describe("MediaEngine webcam frames", () => {
  it("tells the preview when a webcam seek lands, so a paused frame gets its own mask", () => {
    const eng = new MediaEngine({ dir: "C:/p", screen: { file: "screen.mp4", url: "asset://screen" }, webcam: { file: "webcam.mp4", url: "asset://cam" }, mic: null, systemAudio: null, width: 1920, height: 1080, fps: 60, durationMs: 1000 } as never);
    let frames = 0;
    eng.onFrame(() => frames++);
    eng.webcam!.dispatchEvent(new Event("seeked"));
    expect(frames).toBe(1);
    eng.destroy();
  });
});
