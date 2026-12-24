/** The person finder over IPC: raw bytes both ways, never a JSON number array. */
import { afterEach, describe, expect, it } from "vitest";
import { __setInvoke, backend } from "./backend";
import { mockInvoke } from "./mockBackend";

afterEach(() => __setInvoke(null));

describe("person mask command", () => {
  it("sends the pixels as the raw body and reads raw bytes back", async () => {
    const calls: { cmd: string; args: unknown }[] = [];
    __setInvoke(async (cmd, args) => {
      calls.push({ cmd, args });
      return new Uint8Array([0, 128, 255]).buffer as never;
    });
    const rgb = new Uint8Array(256 * 144 * 3);
    expect(Array.from(await backend.personMask(rgb))).toEqual([0, 128, 255]);
    expect(calls).toEqual([{ cmd: "person_mask", args: rgb }]);
  });

  it("the browser demo answers one byte per pixel: a person in the middle, not in the corners", async () => {
    const mask = new Uint8Array(await mockInvoke<ArrayBuffer>("person_mask"));
    expect(mask.length).toBe(256 * 144);
    expect(mask[100 * 256 + 128]).toBe(255);
    expect(mask[0]).toBe(0);
  });
});
