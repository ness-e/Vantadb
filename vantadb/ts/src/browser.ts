// Browser entry point (package export "." under the "browser" condition).
//
// Same unified async facade as the Node entry minus the native backend: the
// napi loader and its .node binaries are Node-only, so `_registerNativeBackend`
// is never called here and `Client.open({ backend: "native" })` rejects with an
// actionable NOT_SUPPORTED (ADR-0069). Import "vantadb/native" directly in Node
// when the raw binding is needed - it is blocked for browsers by its export
// condition.
export { Client, type OpenOptions } from "./client.js";
export * from "./vantadb.js";
