// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { render } from "../test/render";
import { version } from "../../package.json";
import { Sidebar } from "./Sidebar";

describe("Sidebar", () => {
  it("shows the release's version number", async () => {
    const r = await render(<Sidebar />);
    expect(r.container.textContent).toContain(`Frostcap ${version} · MIT`);
    r.unmount();
  });
});
