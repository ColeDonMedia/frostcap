import { describe, expect, it } from "vitest";
import { applyPersonMask, PersonMaskFeed } from "./personMask";

const px = (...alphas: number[]) => new Uint8ClampedArray(alphas.flatMap((a) => [10, 20, 30, a]));
/** A mask picture stores the probability in its colour channels. */
const gray = (...v: number[]) => new Uint8ClampedArray(v.flatMap((p) => [p, p, p, 255]));
const alphas = (d: Uint8ClampedArray) => Array.from(d).filter((_, i) => i % 4 === 3);

describe("applyPersonMask", () => {
  it("has the export's soft edge: smoothstep from 0.35 to 0.65", () => {
    const cam = px(255, 255, 255, 255, 255);
    applyPersonMask(cam, gray(0, 89, 128, 166, 255));
    const a = alphas(cam);
    expect([a[0], a[1], a[3], a[4]]).toEqual([0, 0, 255, 255]);
    expect(Math.abs(a[2] - 128)).toBeLessThan(4);
    expect(Array.from(cam.slice(0, 3))).toEqual([10, 20, 30]);
  });
});

/** A feed whose finder answers only when the test says so. */
function harness() {
  const sent: { resolve: (m: Uint8Array) => void; reject: (e: unknown) => void }[] = [];
  const log = { masks: [] as number[], errors: [] as unknown[] };
  const feed = new PersonMaskFeed<number>(
    () => new Promise<Uint8Array>((resolve, reject) => sent.push({ resolve, reject })),
    () => new Uint8Array(3),
    (m) => log.masks.push(m[0]),
    (e) => log.errors.push(e),
  );
  const settle = () => new Promise((r) => setTimeout(r, 0));
  const answer = async (v: number) => {
    sent.at(-1)!.resolve(new Uint8Array([v]));
    await settle();
  };
  return { feed, sent, log, answer, settle };
}

describe("PersonMaskFeed", () => {
  it("asks once per camera frame, so redrawing a paused frame costs nothing", async () => {
    const h = harness();
    h.feed.request(1, 0);
    h.feed.request(1, 0);
    await h.answer(7);
    h.feed.request(1, 0);
    expect(h.sent.length).toBe(1);
    expect(h.log.masks).toEqual([7]);
  });

  it("keeps one request in flight, then catches up with the newest frame only", async () => {
    const h = harness();
    h.feed.request(1, 0);
    h.feed.request(2, 1);
    h.feed.request(3, 2);
    expect(h.sent.length).toBe(1);
    await h.answer(1);
    // The redraw after that answer asks again, for the frame now on screen.
    h.feed.request(3, 2);
    expect(h.sent.length).toBe(2);
    await h.answer(2);
    expect(h.log.masks).toEqual([1, 2]);
  });

  it("reports a failure once and stops asking", async () => {
    const h = harness();
    h.feed.request(1, 0);
    h.sent[0].reject(new Error("no"));
    await h.settle();
    h.feed.request(2, 1);
    expect(h.sent.length).toBe(1);
    expect(h.log.errors.length).toBe(1);
  });

  it("waits for a frame it can read", () => {
    const h = harness();
    const feed = new PersonMaskFeed<number>(async () => new Uint8Array(), () => null, () => {}, () => {});
    feed.request(1, 0);
    feed.request(1, 0);
    expect(h.log.errors.length).toBe(0);
  });
});
