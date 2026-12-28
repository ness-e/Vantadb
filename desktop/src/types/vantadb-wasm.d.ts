// Ambient declaration for the wasm-bindgen glue that `vantadb-wasm/pkg` emits.
//
// WHY THIS EXISTS
// `vantadb-wasm/pkg/` is a BUILD ARTIFACT: it is gitignored and only appears
// after `wasm-pack build vantadb-wasm --target web` (see
// `desktop/README.md` → "100% in-browser standalone"). `src/transport.ts` and
// `src/vanta-wasm-map.ts` import `Client` from it as a TYPE ONLY, so a clean
// clone could not even typecheck (`TS2307`) and `npm test` failed to resolve
// the module — the suite was un-runnable without a Rust/wasm toolchain.
//
// This declaration gives the type-only imports a real shape without affecting
// the runtime: the JavaScript import stays externalized in Tauri/web builds
// (vite.config.ts) and lazy-loaded in `--mode wasm`, where the generated file
// does exist. If the real pkg is present, TypeScript resolves the actual file
// and prefers it over this wildcard.
//
// Keep this in sync with the methods `src/vanta-wasm-map.ts` calls. When the
// wasm crate grows a command, add it here — the `coverage` test in
// `vanta-wasm-map.test.ts` is what catches a mapping that points at a method
// that does not exist.
declare module "*vantadb-wasm/pkg/vantadb_wasm.js" {
  /** Opaque JSON-ish value crossing the wasm-bindgen boundary. */
  export type VantaWasmValue = unknown;

  export class Client {
    static connect_persistent(name: string): Promise<Client>;
    static connect_idb(name: string): Promise<Client>;

    save(): Promise<void>;
    save_idb(): Promise<void>;

    // Signatures mirror the wasm-bindgen surface 1:1 (these are synchronous
    // calls into the wasm instance; the transport wraps them in an async
    // `call`). Numbers that the core represents as u64 arrive as `bigint`.
    get(namespace: string, key: string): VantaWasmValue;
    put(input: VantaWasmValue): VantaWasmValue;
    put_batch(inputs: VantaWasmValue[]): VantaWasmValue[];
    delete(namespace: string, key: string): VantaWasmValue;
    delete_by_filter(namespace: string, filters: VantaWasmValue): bigint | number;
    list(namespace: string, opts?: VantaWasmValue): VantaWasmValue;
    search(request: VantaWasmValue): VantaWasmValue[];
    operational_metrics(): VantaWasmValue;
  }
}
