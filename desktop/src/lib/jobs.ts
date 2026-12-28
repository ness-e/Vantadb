// Job-backed bulk operations (P2-5): frontend half of `services/jobs.rs`.
//
// `runJobToCompletion` polls `vanta_job_get` until the job leaves `running`
// and always resolves the TERMINAL state (done/failed/cancelled) — the runner
// command resolves the same state, so there is no race between the last poll
// and completion. Cancellation is cooperative: `signal.cancelled = true`
// requests it, the worker stops between chunks, the poll observes `cancelled`.
//
// Testability: every function takes an injectable `call` (default:
// `transport.call`). Unit tests drive the whole protocol with a fake backend;
// the Tauri-only branches are thin wrappers, same pattern as secrets.ts.
import { transport } from "../transport";
import type { IngestItem } from "../vanta";

export type JobStatus = "running" | "done" | "cancelled" | "failed";

export interface JobState {
  id: number;
  kind: string;
  status: JobStatus;
  done: number;
  total: number;
  phase: string;
  result?: unknown;
  error?: string | null;
}

export interface BatchChunkError {
  rows: string;
  message: string;
}

export interface BatchImportResult {
  ids: string[];
  errors: BatchChunkError[];
}

export type IpcCall = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;

export interface CancelSignal {
  cancelled: boolean;
}

/** Partial import after a user cancel — `partial` is what DID land. */
export class ImportCancelledError extends Error {
  readonly partial: BatchImportResult;
  constructor(partial: BatchImportResult) {
    super(`[vanta] import cancelled after ${partial.ids.length} records`);
    this.name = "ImportCancelledError";
    this.partial = partial;
  }
}

function defaultCall<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return transport.call<T>(cmd, args);
}

function sleep(ms: number): Promise<void> {
  return new Promise((r) => setTimeout(r, ms));
}

/** True inside the Tauri shell — job commands exist only there. */
export function supportsJobs(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** Poll until terminal. Never throws for job outcomes (failed/cancelled come
 * back as states); throws only when the job itself is gone or the backend errors. */
export async function runJobToCompletion(
  id: number,
  opts: {
    call?: IpcCall;
    onProgress?: (s: JobState) => void;
    pollMs?: number;
    signal?: CancelSignal;
  } = {},
): Promise<JobState> {
  const call = opts.call ?? defaultCall;
  const pollMs = opts.pollMs ?? 250;
  let cancelRequested = false;
  for (;;) {
    if (opts.signal?.cancelled && !cancelRequested) {
      cancelRequested = true;
      // Best-effort: the worker may finish first — then this is a no-op and
      // the terminal state below says `done`, which is the truth.
      await call("vanta_job_cancel", { id }).catch(() => {});
    }
    const s = await call<JobState>("vanta_job_get", { id });
    if (!s || typeof s !== "object") throw new Error(`[vanta] job ${id} not found`);
    opts.onProgress?.(s);
    if (s.status !== "running") return s;
    await sleep(pollMs);
  }
}

/** Defensive adapter: the runner's result payload → BatchImportResult. */
export function toBatchResult(result: unknown): BatchImportResult {
  if (!result || typeof result !== "object") return { ids: [], errors: [] };
  const r = result as Record<string, unknown>;
  const ids = Array.isArray(r.ids) ? r.ids.filter((x): x is string => typeof x === "string") : [];
  const errors = Array.isArray(r.errors)
    ? r.errors.flatMap((e): BatchChunkError[] => {
        if (!e || typeof e !== "object") return [];
        const o = e as Record<string, unknown>;
        return [
          { rows: typeof o.rows === "string" ? o.rows : "?", message: String(o.message ?? "") },
        ];
      })
    : [];
  return { ids, errors };
}

/** Snapshot every known job, oldest-first (StatusBar poll endpoint). */
export async function jobList(opts: { call?: IpcCall } = {}): Promise<JobState[]> {
  const call = opts.call ?? defaultCall;
  const out = await call<JobState[]>("vanta_job_list");
  return Array.isArray(out) ? out : [];
}

/** Request cancellation of one job. True when the job exists. */
export async function jobCancel(id: number, opts: { call?: IpcCall } = {}): Promise<boolean> {
  const call = opts.call ?? defaultCall;
  return await call<boolean>("vanta_job_cancel", { id });
}

/** Bulk import as a cancellable job (Tauri only — other transports keep the
 * synchronous `ingestBatch`). Resolves the ids on done, throws
 * ImportCancelledError (with `.partial`) on cancel, Error on failure. */
export async function ingestBatchViaJob(
  items: IngestItem[],
  opts: {
    call?: IpcCall;
    onProgress?: (done: number, total: number, phase: string) => void;
    pollMs?: number;
    signal?: CancelSignal;
  } = {},
): Promise<BatchImportResult> {
  const call = opts.call ?? defaultCall;
  const id = await call<number>("vanta_job_create", { kind: "ingest_batch", total: items.length });
  // Started, not awaited: it resolves at completion with the same terminal
  // state the poll loop observes. The noop-catch prevents an unhandled
  // rejection if the runner itself errors (the poll surfaces it as failed).
  const runner = call<JobState>("vanta_ingest_batch_run", { id, records: items });
  runner.catch(() => {});
  const terminal = await runJobToCompletion(id, {
    call,
    pollMs: opts.pollMs,
    signal: opts.signal,
    onProgress: (s) => opts.onProgress?.(s.done, s.total, s.phase),
  });
  await runner.catch(() => {});
  if (terminal.status === "done") return toBatchResult(terminal.result);
  if (terminal.status === "cancelled") throw new ImportCancelledError(toBatchResult(terminal.result));
  throw new Error(
    terminal.error ? `[vanta] import failed: ${terminal.error}` : "[vanta] import failed",
  );
}
