// DESKTOP-26: config de vitest. jsdom para tests de componentes (RTL);
// tests node-only declaran `// @vitest-environment node` (projection.worker).
// globals:true → RTL auto-cleanup corre sin setup file.
import react from "@vitejs/plugin-react";
import { defaultExclude, defineConfig } from "vitest/config";
import { fileURLToPath } from "node:url";

// `src/transport.ts` lazy-imports the wasm-bindgen glue, which is a gitignored
// build artifact (`vantadb-wasm/pkg`, needs wasm-pack). Without this alias the
// import is unresolvable on a clean clone and the whole suite fails to load.
const WASM_STUB = fileURLToPath(new URL("./stubs/vantadb-wasm.ts", import.meta.url));

export default defineConfig({
  plugins: [react()],
  resolve: {
    // Literal specifier as written in `transport.ts`. (A regex alias did not
    // take effect for this relativized dynamic import — verified 2026-10-29.)
    alias: [
      { find: "../../vantadb-wasm/pkg/vantadb_wasm.js", replacement: WASM_STUB },
    ],
  },
  test: {
    environment: "jsdom",
    globals: true,
    // Los *.test.ts que importan "node:test" corren con `node --test`
    // (convención previa a DESKTOP-26) — vitest no los descubre.
    exclude: [
      ...defaultExclude,
      // E2E-VISUAL: los specs Playwright de desktop/e2e/ NO son tests vitest
      // (el default include **/*.spec.ts los descubriría y fallarían).
      "e2e/**",
      "src/consolidate-core.test.ts",
      "src/importDrop.test.ts",
      "src/vanta-wasm-map.test.ts",
      "src/vanta-http-map.test.ts",
      "src/vanta-deep-link.test.ts",
      "src/retrieval-core.test.ts",
      "src/indices-core.test.ts",
      "src/components/export/status-report.test.ts",
      "src/components/export/export-jsonl.test.ts",
    ],
  },
});
