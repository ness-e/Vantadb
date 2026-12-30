// Node/server entry point (package export "." without the browser condition).
//
// Re-exports the whole public surface: the unified async `Client` (ADR-0069)
// over both runtimes plus the `NativeVantaDB` wrapper over the vendored napi
// binding. Browser bundlers resolve the "browser" condition to `browser.ts`
// instead, so the native loader never enters a browser bundle (JS-01,
// ADR-0068 D3).
import { _registerNativeBackend } from "./client.js";
import { NativeVantaDB } from "./native.js";

// The unified facade can use the native backend only where the loader exists.
_registerNativeBackend((path, options) => NativeVantaDB.connect(path, options));

export { Client, type OpenOptions } from "./client.js";
export * from "./vantadb.js";
export * from "./native.js";
