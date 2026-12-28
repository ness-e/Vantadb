// StatusBar: identity + jobs at a glance, honest when offline.
import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { StatusBar } from "./StatusBar";
import type { VantaState } from "../../hooks/useConnectionState";

vi.mock("../../lib/jobs-poll", () => ({
  useJobsPoll: vi.fn(),
  refreshJobs: vi.fn(),
}));

import { useJobsPoll } from "../../lib/jobs-poll";

const mockedPoll = vi.mocked(useJobsPoll);

function state(over: Partial<VantaState> = {}): VantaState {
  return {
    active: { id: "c1", name: "local", via: "native", status: "connected" },
    healthStatus: "ok",
    ...over,
  } as VantaState;
}

describe("StatusBar", () => {
  it("shows connection identity and version when healthy", () => {
    mockedPoll.mockReturnValue({ active: [], error: null, polledAt: 1 });
    render(<StatusBar state={state()} lang="es" />);
    expect(screen.getByText("local · conectado")).toBeDefined();
    expect(screen.getByText(/^v/)).toBeDefined();
  });

  it("shows no-backend and job count with errors kept muted", () => {
    // NOTE: the running-only filter lives in useJobsPoll (tested there);
    // StatusBar renders whatever the hook hands it.
    mockedPoll.mockReturnValue({
      active: [{ id: 1, kind: "ingest_batch", status: "running", done: 2, total: 9, phase: "" }],
      error: "ipc down",
      polledAt: 1,
    });
    render(<StatusBar state={state({ active: null, healthStatus: "err" })} lang="en" />);
    expect(screen.getByText("no backend")).toBeDefined();
    // Only running jobs count (1, not 2).
    expect(screen.getByText("1 jobs")).toBeDefined();
    expect(screen.getByText("jobs: error")).toBeDefined();
  });
});
