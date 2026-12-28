// jobs.ts protocol tests — a scripted fake backend drives create/run/get/
// cancel through toBatchResult/ImportCancelledError without Tauri.
import { describe, expect, it, vi } from "vitest";
import {
  ImportCancelledError,
  ingestBatchViaJob,
  runJobToCompletion,
  supportsJobs,
  toBatchResult,
  type IpcCall,
  type JobState,
} from "./jobs";

function running(over: Partial<JobState> = {}): JobState {
  return {
    id: 1,
    kind: "ingest_batch",
    status: "running",
    done: 0,
    total: 10,
    phase: "",
    ...over,
  };
}

describe("toBatchResult", () => {
  it("adapts the runner payload and tolerates malformed shapes", () => {
    expect(toBatchResult({ ids: ["a", "b"], errors: [{ rows: "0-1", message: "x" }] })).toEqual({
      ids: ["a", "b"],
      errors: [{ rows: "0-1", message: "x" }],
    });
    expect(toBatchResult(null)).toEqual({ ids: [], errors: [] });
    expect(toBatchResult({ ids: [1, "a"], errors: [null, {}] })).toEqual({
      ids: ["a"],
      errors: [{ rows: "?", message: "" }],
    });
  });
});

describe("runJobToCompletion", () => {
  it("polls until terminal and reports progress", async () => {
    const states: JobState[] = [
      running({ done: 2, phase: "chunk 1/5" }),
      running({ done: 10, phase: "chunk 5/5" }),
      { ...running({ done: 10 }), status: "done", result: { ids: ["a"] } },
    ];
    const call = vi.fn(async <T>(cmd: string): Promise<T> => {
      if (cmd === "vanta_job_get") return states.shift() as T;
      throw new Error(`unexpected ${cmd}`);
    }) as IpcCall;
    const seen: JobState[] = [];
    const out = await runJobToCompletion(1, { call, pollMs: 1, onProgress: (s) => seen.push(s) });
    expect(out.status).toBe("done");
    expect(seen.map((s) => s.done)).toEqual([2, 10, 10]);
    expect(call).toHaveBeenCalledWith("vanta_job_get", { id: 1 });
  });

  it("missing job throws instead of polling forever", async () => {
    const call = (async () => null) as IpcCall;
    await expect(runJobToCompletion(9, { call, pollMs: 1 })).rejects.toThrow("job 9 not found");
  });

  it("cancel signal requests cancel once and keeps polling to terminal", async () => {
    const calls: string[] = [];
    const signal = { cancelled: false };
    const call = (async <T>(cmd: string): Promise<T> => {
      calls.push(cmd);
      if (cmd === "vanta_job_cancel") return true as T;
      if (signal.cancelled) {
        // Worker stopped after the request.
        return { ...running({ done: 4 }), status: "cancelled" } as T;
      }
      return running({ done: 1 }) as T;
    }) as IpcCall;
    // Cancel mid-poll.
    setTimeout(() => {
      signal.cancelled = true;
    }, 5);
    const out = await runJobToCompletion(1, { call, pollMs: 1, signal });
    expect(out.status).toBe("cancelled");
    expect(calls.filter((c) => c === "vanta_job_cancel")).toHaveLength(1);
  });
});

describe("ingestBatchViaJob", () => {
  const items = [{ namespace: "d", text: "hi", metadata: {} }];

  it("creates, runs and resolves ids on done", async () => {
    const order: string[] = [];
    const call = (async <T>(cmd: string): Promise<T> => {
      order.push(cmd);
      if (cmd === "vanta_job_create") return 7 as T;
      if (cmd === "vanta_ingest_batch_run") return { ...running({ id: 7 }), status: "done", result: { ids: ["k"], errors: [] } } as T;
      if (cmd === "vanta_job_get") return { ...running({ id: 7 }), status: "done", result: { ids: ["k"], errors: [] } } as T;
      throw new Error(`unexpected ${cmd}`);
    }) as IpcCall;
    const progress: Array<[number, number, string]> = [];
    const out = await ingestBatchViaJob(items, {
      call,
      pollMs: 1,
      onProgress: (d, t, p) => progress.push([d, t, p]),
    });
    expect(out).toEqual({ ids: ["k"], errors: [] });
    expect(order[0]).toBe("vanta_job_create");
    expect(progress.length).toBeGreaterThan(0);
  });

  it("cancel surfaces ImportCancelledError with the partial result", async () => {
    const signal = { cancelled: true };
    const call = (async <T>(cmd: string): Promise<T> => {
      if (cmd === "vanta_job_create") return 7 as T;
      if (cmd === "vanta_ingest_batch_run")
        return { ...running({ id: 7, done: 3 }), status: "cancelled", result: { ids: ["a", "b", "c"], errors: [] } } as T;
      if (cmd === "vanta_job_cancel") return true as T;
      if (cmd === "vanta_job_get")
        return { ...running({ id: 7, done: 3 }), status: "cancelled", result: { ids: ["a", "b", "c"], errors: [] } } as T;
      throw new Error(`unexpected ${cmd}`);
    }) as IpcCall;
    const err = await ingestBatchViaJob(items, { call, pollMs: 1, signal }).catch((e) => e);
    expect(err).toBeInstanceOf(ImportCancelledError);
    expect((err as ImportCancelledError).partial.ids).toEqual(["a", "b", "c"]);
  });

  it("failed jobs throw with the backend message", async () => {
    const call = (async <T>(cmd: string): Promise<T> => {
      if (cmd === "vanta_job_create") return 7 as T;
      if (cmd === "vanta_ingest_batch_run")
        return { ...running({ id: 7 }), status: "failed", error: "disk full" } as T;
      if (cmd === "vanta_job_get")
        return { ...running({ id: 7 }), status: "failed", error: "disk full" } as T;
      throw new Error(`unexpected ${cmd}`);
    }) as IpcCall;
    await expect(ingestBatchViaJob(items, { call, pollMs: 1 })).rejects.toThrow("disk full");
  });
});

describe("supportsJobs", () => {
  it("is false outside Tauri (jsdom)", () => {
    expect(supportsJobs()).toBe(false);
  });
});
