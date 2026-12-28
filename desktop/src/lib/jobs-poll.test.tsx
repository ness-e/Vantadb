// useJobsPoll: one shared interval, active-only snapshot, Tauri-gated.
import { act, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useJobsPoll } from "./jobs-poll";
import { jobList, supportsJobs } from "./jobs";

vi.mock("./jobs", async (importOriginal) => {
  const mod = await importOriginal<typeof import("./jobs")>();
  return { ...mod, jobList: vi.fn(), supportsJobs: vi.fn() };
});

const mockedList = vi.mocked(jobList);
const mockedSupports = vi.mocked(supportsJobs);

function Probe({ onSnap }: { onSnap?: (s: ReturnType<typeof useJobsPoll>) => void }) {
  const s = useJobsPoll();
  onSnap?.(s);
  return null;
}

function running(id: number) {
  return { id, kind: "ingest_batch", status: "running", done: 1, total: 10, phase: "" };
}

beforeEach(() => {
  vi.useFakeTimers();
  mockedSupports.mockReturnValue(true);
  mockedList.mockReset();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("useJobsPoll", () => {
  it("exposes only running jobs and polls on one interval", async () => {
    mockedList.mockResolvedValue([
      running(1),
      { ...running(2), status: "done" },
      { ...running(3), status: "failed" },
    ] as never);
    const snaps: number[] = [];
    const view = render(
      <>
        <Probe onSnap={(s) => snaps.push(s.active.length)} />
        <Probe />
      </>,
    );
    await act(async () => {});
    expect(mockedList).toHaveBeenCalledTimes(1);
    expect(snaps[snaps.length - 1]).toBe(1);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });
    expect(mockedList).toHaveBeenCalledTimes(2); // shared, not per consumer
    view.unmount();
  });

  it("stays empty without polling outside Tauri", async () => {
    mockedSupports.mockReturnValue(false);
    const view = render(<Probe />);
    await act(async () => {});
    expect(mockedList).not.toHaveBeenCalled();
    view.unmount();
  });

  it("surfaces backend errors without throwing", async () => {
    mockedList.mockRejectedValueOnce(new Error("ipc down"));
    let err: string | null = "unset";
    const view = render(<Probe onSnap={(s) => (err = s.error)} />);
    await act(async () => {});
    expect(err).toBe("ipc down");
    view.unmount();
  });
});
