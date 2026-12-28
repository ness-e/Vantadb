// Outside Tauri the hook cannot exist, so the drain is always empty.
import { describe, expect, it } from "vitest";
import { crashTake } from "./crash";

describe("crashTake", () => {
  it("resolves an empty list outside Tauri (no invoke call)", async () => {
    await expect(crashTake()).resolves.toEqual([]);
  });
});
