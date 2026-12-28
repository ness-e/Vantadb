// In-app updater wiring (Batch B3): pure `UpdateState` + `updateReducer`
// (fully unit-tested, no invoke calls) plus thin async wrappers around the
// updater/process plugins for the UI layer.

export type UpdateState =
  | { status: "idle" }
  | { status: "checking" }
  | { status: "available"; version: string; notes: string | null }
  | { status: "up-to-date" }
  | { status: "downloading" }
  | { status: "downloaded"; version: string }
  | { status: "error"; message: string };

export type UpdateEvent =
  | { type: "check" }
  | { type: "checking" }
  | { type: "available"; version: string; notes?: string | null }
  | { type: "up-to-date" }
  | { type: "downloading" }
  | { type: "downloaded"; version?: string }
  | { type: "error"; message: string };

export const initialUpdateState: UpdateState = { status: "idle" };

/** Pure reducer: every UI transition is a pure function of (state, event). */
export function updateReducer(_state: UpdateState, event: UpdateEvent): UpdateState {
  switch (event.type) {
    case "check":
    case "checking":
      return { status: "checking" };
    case "available":
      return { status: "available", version: event.version, notes: event.notes ?? null };
    case "up-to-date":
      return { status: "up-to-date" };
    case "downloading":
      return { status: "downloading" };
    case "downloaded":
      return { status: "downloaded", version: event.version ?? "" };
    case "error":
      return { status: "error", message: event.message };
  }
}

function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** Check for updates; resolves the available version or null when current. */
export async function checkForUpdates(): Promise<{ version: string; notes: string | null } | null> {
  if (!inTauri()) return null;
  const { check } = await import("@tauri-apps/plugin-updater");
  try {
    const update = await check();
    if (update === null) return null;
    const out = { version: update.version, notes: update.body ?? null };
    await update.close();
    return out;
  } catch {
    // No update endpoint configured in dev builds — treat as up-to-date.
    return null;
  }
}

/** Download, install and restart into the pending update. */
export async function installAndRestart(): Promise<void> {
  const { check } = await import("@tauri-apps/plugin-updater");
  const { relaunch } = await import("@tauri-apps/plugin-process");
  const update = await check();
  if (update === null) return;
  await update.downloadAndInstall();
  await relaunch();
}
