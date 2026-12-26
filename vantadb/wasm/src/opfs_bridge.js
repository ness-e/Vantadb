// OPFS Bridge — JS helper functions callable from Rust via wasm-bindgen.
//
// These functions are exposed as top-level exports so Rust code can import
// them through `#[wasm_bindgen(module = "/src/opfs_bridge.js")]`.

/**
 * Open or create a file inside an OPFS directory handle.
 * @param {FileSystemDirectoryHandle} dirHandle
 * @param {string} path
 * @param {boolean} create
 * @returns {Promise<FileSystemFileHandle|null>}
 */
export async function openFile(dirHandle, path, create) {
  try {
    return await dirHandle.getFileHandle(path, { create });
  } catch (e) {
    if (!create && e?.name === "NotFoundError") {
      return null;
    }
    throw e;
  }
}

/**
 * Read the full contents of a FileSystemFileHandle as a Uint8Array.
 * @param {FileSystemFileHandle} handle
 * @returns {Promise<Uint8Array>}
 */
export async function readFile(handle) {
  const file = await handle.getFile();
  const buffer = await file.arrayBuffer();
  return new Uint8Array(buffer);
}

/**
 * Write data to a FileSystemFileHandle (replaces contents).
 * @param {FileSystemFileHandle} handle
 * @param {Uint8Array} data
 * @returns {Promise<void>}
 */
export async function writeFile(handle, data) {
  const writable = await handle.createWritable();
  await writable.write(data);
  await writable.close();
}

/**
 * Append data to a FileSystemFileHandle.
 * @param {FileSystemFileHandle} handle
 * @param {Uint8Array} data
 * @returns {Promise<void>}
 */
export async function appendFile(handle, data) {
  // Compute current size before opening the writable stream: keepExistingData
  // alone still starts at offset 0 and would overwrite the head of the file.
  const { size } = await handle.getFile();
  const writable = await handle.createWritable({ keepExistingData: true });
  await writable.write({ type: "write", data, position: size });
  await writable.close();
}

/**
 * Create a dedicated Web Worker from a dynamically built blob URL.
 * The worker script includes a minimal onmessage handler that posts
 * back the received data (the Rust WASM worker module takes over
 * once initialised).
 * @returns {Worker}
 */
export function spawnOpfsWorker() {
  const blob = new Blob(
    [
      `self.onmessage = function (e) {
        // Forward messages to the WASM module once it registers its handler.
        if (self.__opfsWorkerHandler) {
          self.__opfsWorkerHandler(e);
        } else {
          self.postMessage({ type: 'error', payload: { message: 'worker handler not registered' } });
        }
      };
      self.__opfsWorkerHandler = null;
      self.__registerOpfsHandler = function (handler) {
        self.__opfsWorkerHandler = handler;
      };`,
    ],
    { type: "application/javascript" },
  );
  return new Worker(URL.createObjectURL(blob));
}

/**
 * Register auto-save handlers for a VantaDB instance.
 *
 * Attaches listeners for `visibilitychange` (with debounce) and `pagehide`
 * events that call `db.try_auto_save()` when the document becomes hidden or
 * is about to unload.
 *
 * `beforeunload` is intentionally NOT used: it cannot await asynchronous
 * OPFS/IndexedDB writes, disables the browser back-forward cache (bfcache),
 * and does not fire reliably on mobile browsers.
 *
 * @param {Object} db - VantaDB instance (returned from connect_persistent/connect_idb/connect_worker)
 * @param {Object} [options] - Configuration options
 * @param {number} [options.debounceMs=2000] - Debounce time for visibilitychange in milliseconds
 * @param {number} [options.pageHideTimeoutMs=100] - Max wait for async save on pagehide in milliseconds
 * @returns {Function} Unregister function to clean up event listeners
 *
 * @example
 * import { registerAutoSave } from "vantadb/wasm/src/opfs_bridge.js";
 * const db = await VantaDB.connect_persistent("my-db");
 * db.enable_auto_save();
 * const unregister = registerAutoSave(db);
 * // Later, to stop auto-save:
 * unregister();
 */
export function registerAutoSave(db, options = {}) {
  const debounceMs = options.debounceMs ?? 2000;
  const pageHideTimeoutMs = options.pageHideTimeoutMs ?? 100;
  let debounceTimer = null;
  let isSaving = false;

  const clearDebounce = () => {
    if (debounceTimer !== null) {
      clearTimeout(debounceTimer);
      debounceTimer = null;
    }
  };

  const attemptSave = async () => {
    if (isSaving) return;
    isSaving = true;
    try {
      // Call the WASM try_auto_save method
      await db.try_auto_save();
    } catch (e) {
      console.warn("[vantadb] auto-save failed:", e);
    } finally {
      isSaving = false;
    }
  };

  const handleVisibilityChange = () => {
    if (document.visibilityState === "hidden") {
      // Debounce: wait for debounceMs before attempting save
      clearDebounce();
      debounceTimer = setTimeout(() => {
        debounceTimer = null;
        void attemptSave();
      }, debounceMs);
    }
  };

  const handlePageHide = async () => {
    // Cancel any queued debounced save so it cannot fire late (e.g. after bfcache restore).
    clearDebounce();
    if (isSaving) return;
    isSaving = true;

    let timeoutId = null;
    try {
      // Swallow post-timeout rejections to avoid unhandled promise rejections on unload.
      const savePromise = Promise.resolve()
        .then(() => db.try_auto_save())
        .catch((e) => {
          console.warn("[vantadb] auto-save failed on pagehide:", e);
        });
      const timeoutPromise = new Promise((resolve) => {
        timeoutId = setTimeout(resolve, pageHideTimeoutMs);
      });
      await Promise.race([savePromise, timeoutPromise]);
    } finally {
      if (timeoutId !== null) {
        clearTimeout(timeoutId);
      }
      // Reset so subsequent saves keep working if the page is restored from bfcache.
      isSaving = false;
    }
  };

  document.addEventListener("visibilitychange", handleVisibilityChange);
  window.addEventListener("pagehide", handlePageHide);

  // Return unregister function
  return () => {
    document.removeEventListener("visibilitychange", handleVisibilityChange);
    window.removeEventListener("pagehide", handlePageHide);
    clearDebounce();
  };
}

/**
 * Unregister auto-save handlers.
 *
 * @param {Function} unregister - The function returned by registerAutoSave
 */
export function unregisterAutoSave(unregister) {
  if (typeof unregister === "function") {
    unregister();
  }
}

// Side-effect: auto-register the worker helper on `globalThis` so consumers
// using `connect_worker(path)` do not need to manually inject it. This mirrors
// the DuckDB-WASM glue pattern (`@duckdb/duckdb-wasm` registers its worker
// creator as a module side effect). Guarded to browser contexts to avoid
// polluting Node / jsdom test environments.
if (typeof window !== "undefined" && typeof globalThis !== "undefined") {
  globalThis.spawnOpfsWorker = spawnOpfsWorker;
}
