import { describe, expect, it } from "vitest";
import capability from "../../src-tauri/capabilities/default.json";

describe("main window permissions", () => {
  // App.tsx listens with onCloseRequested, and Tauri's JS then closes the window with destroy().
  // Without this permission that call is refused and the window never closes.
  it("allows destroying the window, so closing it works", () => {
    expect(capability.permissions).toContain("core:window:allow-destroy");
  });
});
