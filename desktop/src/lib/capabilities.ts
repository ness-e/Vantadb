// Transport capabilities (P2-6): what the ACTIVE transport can do, derived
// from the mapping tables — not from documentation.
//
// - Tauri IPC: every command is registered in the shell → all true.
// - HTTP: the embedded server exposes /api/v2/* for everything except
//   multi-connection management, local ONNX embeddings and the audit log
//   (vanta-http-map.ts rejects those as Tauri-only; its tests pin the list).
// - WASM: the wasm-bindgen Client only wraps the record store + search +
//   metrics. IQL, traversals, namespace stats, audit, version history,
//   multi-connection, server-side export and embeddings are rejected with a
//   documented error (vanta-wasm-map.ts `unsupported(...)`, coverage-tested).
//
// UI rule: a control that cannot work on the active transport renders
// DISABLED with the reason (CapabilityGate) — it must never render enabled
// and fail at click time.
import { useMemo } from "react";
import { HttpBackend, TauriBackend, WasmBackend, transport } from "../transport";

export type TransportKind = "tauri" | "http" | "wasm";

export function transportKind(t = transport): TransportKind {
  if (t instanceof TauriBackend) return "tauri";
  if (t instanceof WasmBackend) return "wasm";
  if (t instanceof HttpBackend) return "http";
  // Unknown future transport: behave like the weakest (fail closed, P4).
  return "wasm";
}

export interface TransportCapabilities {
  /** IQL console + autocomplete. */
  iql: boolean;
  /** BFS/DFS/degree traversals + node expand. */
  graphTraversal: boolean;
  /** Per-namespace stats (counts, expiring buckets). */
  namespaceStats: boolean;
  /** Audit event log. */
  auditLog: boolean;
  /** Record version history + revert. */
  versionHistory: boolean;
  /** Multiple named connections + profiles. */
  multiConnection: boolean;
  /** Server-side export to a path. */
  serverExport: boolean;
  /** OS keychain for tokens. */
  keychain: boolean;
  /** Native file pickers. */
  nativePickers: boolean;
}

/** Pure matrix — unit-tested for all three kinds. */
export function capabilitiesFor(kind: TransportKind): TransportCapabilities {
  switch (kind) {
    case "tauri":
      return {
        iql: true,
        graphTraversal: true,
        namespaceStats: true,
        auditLog: true,
        versionHistory: true,
        multiConnection: true,
        serverExport: true,
        keychain: true,
        nativePickers: true,
      };
    case "http":
      return {
        iql: true,
        graphTraversal: true,
        namespaceStats: true,
        auditLog: false,
        versionHistory: true,
        multiConnection: false,
        serverExport: true,
        keychain: false,
        nativePickers: false,
      };
    case "wasm":
      return {
        iql: false,
        graphTraversal: false,
        namespaceStats: false,
        auditLog: false,
        versionHistory: false,
        multiConnection: false,
        serverExport: false,
        keychain: false,
        nativePickers: false,
      };
  }
}

/** Capabilities of the active transport. Stable reference — the transport is
 * fixed at module load, so this never changes within a session. */
export function useTransportCapabilities(): TransportCapabilities {
  return useMemo(() => capabilitiesFor(transportKind()), []);
}
