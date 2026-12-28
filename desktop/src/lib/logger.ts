// Unified logging (Batch B1): inside Tauri forward to the Rust log backend
// via `@tauri-apps/plugin-log`; in a plain browser fall back to `console.*`.
// Tauri detection mirrors `src/transport.ts` (`__TAURI_INTERNALS__`).
function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function viaPlugin(
  level: "debug" | "info" | "warn" | "error",
  msg: string,
): Promise<void> {
  const mod = await import("@tauri-apps/plugin-log");
  await mod[level](msg);
}

function fallback(level: "debug" | "info" | "warn" | "error", msg: string): void {
  console[level](msg);
}

export function logDebug(msg: string): void {
  if (inTauri()) void viaPlugin("debug", msg).catch(() => fallback("debug", msg));
  else fallback("debug", msg);
}

export function logInfo(msg: string): void {
  if (inTauri()) void viaPlugin("info", msg).catch(() => fallback("info", msg));
  else fallback("info", msg);
}

export function logWarn(msg: string): void {
  if (inTauri()) void viaPlugin("warn", msg).catch(() => fallback("warn", msg));
  else fallback("warn", msg);
}

export function logError(msg: string): void {
  if (inTauri()) void viaPlugin("error", msg).catch(() => fallback("error", msg));
  else fallback("error", msg);
}
