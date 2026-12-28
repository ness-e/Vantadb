// Shared poller for `vanta_job_list` (P3-5 StatusBar). Same proven pattern as
// useMetricsPoll (DESKTOP-29): one module-level store + one interval (5s)
// regardless of consumer count; starts with the first subscriber, stops with
// the last. Consumers read `active` (running jobs, oldest-first), `error` and
// `polledAt`. Outside Tauri the command does not exist — resolve [] instead
// of polling a rejection every 5s.
import { useSyncExternalStore } from "react";
import { jobList, supportsJobs, type JobState } from "./jobs";

const POLL_MS = 5000;

export interface JobsSnapshot {
  /** Running jobs, oldest-first. */
  active: JobState[];
  error: string | null;
  polledAt: number | null;
}

let snap: JobsSnapshot = { active: [], error: null, polledAt: null };
let timer: number | undefined;
let inFlight = false;
const listeners = new Set<() => void>();

function emit(): void {
  for (const l of listeners) l();
}

async function tick(): Promise<void> {
  if (inFlight) return; // slow backend: skip tick instead of piling up calls
  inFlight = true;
  try {
    const all = await jobList();
    snap = {
      active: all.filter((j) => j.status === "running"),
      error: null,
      polledAt: Date.now(),
    };
  } catch (e) {
    snap = { ...snap, error: e instanceof Error ? e.message : String(e) };
  } finally {
    inFlight = false;
  }
  emit();
}

function subscribe(listener: () => void): () => void {
  if (listeners.size === 0) {
    if (supportsJobs()) {
      void tick();
      timer = window.setInterval(tick, POLL_MS);
    } else {
      snap = { active: [], error: null, polledAt: null };
    }
  }
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0 && timer !== undefined) {
      window.clearInterval(timer);
      timer = undefined;
    }
  };
}

function getSnapshot(): JobsSnapshot {
  return snap;
}

/** Single shared subscription to `vanta_job_list` — use instead of per-component polls. */
export function useJobsPoll(): JobsSnapshot {
  return useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
}

/** Force an immediate poll (e.g. after a cancel lands). */
export function refreshJobs(): void {
  void tick();
}
