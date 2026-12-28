// Resolution stub for the wasm-bindgen glue (`vantadb-wasm/pkg/vantadb_wasm.js`).
//
// `src/transport.ts` lazy-imports that module inside `WasmBackend`. The module
// is a gitignored BUILD ARTIFACT (needs a Rust + wasm-pack toolchain), so on a
// clean clone neither vitest nor the Vite dev server can resolve it — not
// because of a defect, but because of a missing artifact.
//
// Consumers of this stub (all resolve the same specifier to this file):
// - vitest.config.ts (unit tests never execute the WASM transport — no wasm
//   instance in jsdom);
// - vite.config.ts in `serve` mode only (dev never executes the WASM
//   transport either; `--mode wasm` and production builds use the real
//   artifact or keep the externalized import).
//
// Every member throws if it is ever actually called, which keeps the failure
// loud instead of silently returning `undefined`.
const NOT_AVAILABLE =
  "vantadb-wasm/pkg is a build artifact (run: wasm-pack build vantadb-wasm --target web); " +
  "this transport cannot run without it.";

function unavailable(): never {
  throw new Error(NOT_AVAILABLE);
}

export class Client {
  static connect_persistent(): never {
    return unavailable();
  }
  static connect_idb(): never {
    return unavailable();
  }
  save(): never {
    return unavailable();
  }
  save_idb(): never {
    return unavailable();
  }
  get(): never {
    return unavailable();
  }
  put(): never {
    return unavailable();
  }
  put_batch(): never {
    return unavailable();
  }
  delete(): never {
    return unavailable();
  }
  delete_by_filter(): never {
    return unavailable();
  }
  list(): never {
    return unavailable();
  }
  search(): never {
    return unavailable();
  }
  operational_metrics(): never {
    return unavailable();
  }
}

export default { Client };
