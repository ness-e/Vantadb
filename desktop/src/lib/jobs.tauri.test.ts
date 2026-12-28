// Tauri-path tests for jobs.ts: `mockIPC` installs a fake backend so
// `"__TAURI_INTERNALS__" in window` is true and `invoke` works headless.
// Unlike jobs.test.ts (injectable `call` fakes), these drive the real
// `invoke` wire — the same path production uses inside the Tauri shell.
import { afterEach, describe, expect, it } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  ImportCancelledError,
  ingestBatchViaJob,
  supportsJobs,
  type IpcCall,
  type JobState,
} from "./jobs";

afterEach(() => {
  clearMocks();
});

/** Production Tauri path: jobs.ts defaults to `transport.call`, so tests pass
 * an invoke-backed call — the exact wire `TauriBackend` uses. */
const tauriCall: IpcCall = <T>(cmd: string, args?: Record<string, unknown>) =>
  invoke<T>(cmd, args);

const TERMINAL_DONE: JobState = {
  id: 7,
  kind: "ingest_batch",
  status: "done",
  done: 2,
  total: 2,
  phase: "",
  result: { ids: ["a", "b"], errors: [] },
};

const items = [
  { namespace: "d", text: "one", metadata: {} },
  { namespace: "d", text: "two", metadata: {} },
];

describe("jobs Tauri path (mockIPC)", () => {
  it("supportsJobs() is true under mocks", () => {
    mockIPC(() => {});
    expect("__TAURI_INTERNALS__" in window).toBe(true);
    expect(supportsJobs()).toBe(true);
  });

  it("ingestBatchViaJob resolves ids over invoke and reports progress", async () => {
    const queue: JobState[] = [
      { ...TERMINAL_DONE, status: "running", done: 1, phase: "chunk 1/2", result: undefined },
      TERMINAL_DONE,
    ];
    mockIPC((cmd) => {
      if (cmd === "vanta_job_create") return 7;
      if (cmd === "vanta_ingest_batch_run") return TERMINAL_DONE;
      if (cmd === "vanta_job_get") return queue.shift() ?? TERMINAL_DONE;
    });
    const progress: Array<[number, number, string]> = [];
    const out = await ingestBatchViaJob(items, {
      call: tauriCall,
      pollMs: 1,
      onProgress: (d, t, p) => progress.push([d, t, p]),
    });
    expect(out).toEqual({ ids: ["a", "b"], errors: [] });
    expect(progress.length).toBeGreaterThan(0);
    expect(progress.at(-1)).toEqual([2, 2, ""]);
  });

  it("cancel signal invokes vanta_job_cancel and throws ImportCancelledError with partial ids", async () => {
    const seen: string[] = [];
    const partial: JobState = {
      id: 7,
      kind: "ingest_batch",
      status: "cancelled",
      done: 1,
      total: 2,
      phase: "",
      result: { ids: ["a"], errors: [] },
    };
    mockIPC((cmd) => {
      seen.push(cmd);
      if (cmd === "vanta_job_create") return 7;
      if (cmd === "vanta_ingest_batch_run") return partial;
      if (cmd === "vanta_job_cancel") return true;
      if (cmd === "vanta_job_get") return partial;
    });
    const err = await ingestBatchViaJob(items, {
      call: tauriCall,
      pollMs: 1,
      signal: { cancelled: true },
    }).catch((e) => e);
    expect(err).toBeInstanceOf(ImportCancelledError);
    expect((err as ImportCancelledError).partial).toEqual({ ids: ["a"], errors: [] });
    expect(seen).toContain("vanta_job_cancel");
  });
});
