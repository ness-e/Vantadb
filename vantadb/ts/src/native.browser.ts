// Browser stub for the "vantadb/native" subpath (package export "browser").
//
// The native backend is a Node-only napi addon: there is no .node for browsers
// and it must never enter a browser bundle (JS-01, ADR-0068 D3). Failing here
// with a clear message beats a bundler resolution error or, worse, shipping the
// loader.
throw new Error("vantadb/native is Node-only: use the WASM Client from 'vantadb' in the browser");

export {};
