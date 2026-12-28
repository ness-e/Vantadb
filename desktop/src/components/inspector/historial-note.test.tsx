// HistorialTab under the WASM capability matrix: version history is absent,
// so the tab must render the unavailable note WITHOUT fetching (the gate
// must prevent the doomed `versions()` call).
import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import type { MemoryRecord } from "../../vanta";

vi.mock("../../lib/capabilities", async (importOriginal) => {
  const mod = await importOriginal<typeof import("../../lib/capabilities")>();
  return { ...mod, useTransportCapabilities: () => mod.capabilitiesFor("wasm") };
});

import HistorialTab from "./historial-tab";

const RECORD: MemoryRecord = {
  id: "k1",
  namespace: "ns",
  text: "hello",
  version: 1,
};

describe("HistorialTab without versionHistory (wasm matrix)", () => {
  it("renders the unavailable note and never fetches", async () => {
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockRejectedValue(new Error("must not fetch"));
    try {
      render(<HistorialTab record={RECORD} onSaved={() => {}} onError={() => {}} lang="es" />);
      expect(
        screen.getByText("Historial de versiones no disponible"),
      ).toBeDefined();
      expect(screen.getByText(/no guarda historial de versiones/i)).toBeDefined();
      // Let the gated effect settle — the gate must skip loadVersions entirely.
      await new Promise((r) => setTimeout(r, 20));
      expect(fetchSpy).not.toHaveBeenCalled();
    } finally {
      fetchSpy.mockRestore();
    }
  });
});
