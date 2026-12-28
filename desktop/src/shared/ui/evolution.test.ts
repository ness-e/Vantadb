// Evolution tokens (Task 1): shadow-overlay only floats, panels separate by fill.
import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";

describe("evolution tokens", () => {
  it("defines shadow-overlay + flat panel utilities", () => {
    const css = fs.readFileSync(path.join(__dirname, "..", "..", "index.css"), "utf8");
    expect(css).toContain("--shadow-overlay");
    expect(css).toContain("panel-flat");
    expect(css).toContain("panel-nested");
  });
});
