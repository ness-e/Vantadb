// Browser entry point (package export "." under the "browser" condition).
//
// Same public surface as the Node entry minus the native backend: the napi
// loader and its .node binaries are Node-only, and shipping the loader into a
// browser bundle is exactly the drift JS-01 removes (ADR-0068 D3). Import
// "vantadb/native" directly in Node when the raw binding is needed - it is
// blocked for browsers by its `"browser": null` export condition.
export * from "./vantadb.js";
