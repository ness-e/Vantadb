// navigation.ts: 7 groups cover all 12 surfaces exactly once; pinned ajustes
// stands apart. If a surface is added/renamed, THIS test fails first.
import { describe, expect, it } from "vitest";
import { groupOf, groupSurfaces, NAV_GROUPS, PINNED_SURFACE } from "./navigation";
import { SURFACES } from "./routes";

describe("NAV_GROUPS", () => {
  it("has 7 destinations plus pinned settings", () => {
    expect(NAV_GROUPS).toHaveLength(7);
    expect(PINNED_SURFACE).toBe("ajustes");
  });

  it("covers every surface exactly once (no orphans, no duplicates)", () => {
    const covered = NAV_GROUPS.flatMap(groupSurfaces);
    expect([...covered, PINNED_SURFACE].sort()).toEqual([...SURFACES].sort());
  });

  it("groupOf resolves primaries and secondaries", () => {
    expect(groupOf("memorias")?.id).toBe("data");
    expect(groupOf("papelera")?.id).toBe("data");
    expect(groupOf("iql")?.id).toBe("graph");
    expect(groupOf("ajustes")).toBeNull();
  });
});
