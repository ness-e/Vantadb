// Node/server entry point (package export "." without the browser condition).
//
// Re-exports the whole public surface: the WASM-backed `Client` (works in every
// runtime) plus the `NativeVantaDB` wrapper over the vendored napi binding.
// Browser bundlers resolve the "browser" condition to `browser.ts` instead, so
// the native loader never enters a browser bundle (JS-01, ADR-0068 D3).
export * from "./vantadb.js";
export * from "./native.js";
