// Crash-report drain (P1-1c): records written by the Rust panic hook into the
// app log dir, shown once on next start by CrashNotice. Outside Tauri there is
// no hook and no dir — always a clean start, no invoke call.
import { invoke } from "@tauri-apps/api/core";

export interface CrashReport {
  name: string;
  content: string;
}

export async function crashTake(): Promise<CrashReport[]> {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return [];
  return await invoke<CrashReport[]>("vanta_crash_take");
}
