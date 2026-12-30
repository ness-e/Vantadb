// FIND-1163: Unit tests for OPFS bridge JS helpers (`vantadb/wasm/src/opfs_bridge.js`).
// Runs directly under Node's built-in test runner: `node --test vantadb/wasm/tests/opfs_bridge.test.mjs`.

import assert from "node:assert/strict";
import { afterEach, beforeEach, describe, it } from "node:test";
import {
  appendFile,
  openFile,
  readFile,
  registerAutoSave,
  unregisterAutoSave,
  writeFile,
} from "../src/opfs_bridge.js";

function createEventTarget() {
  const listeners = new Map();
  return {
    visibilityState: "visible",
    addEventListener(type, fn) {
      const list = listeners.get(type) ?? [];
      list.push(fn);
      listeners.set(type, list);
    },
    removeEventListener(type, fn) {
      const list = listeners.get(type) ?? [];
      listeners.set(
        type,
        list.filter((l) => l !== fn),
      );
    },
    dispatch(type, event = {}) {
      for (const fn of [...(listeners.get(type) ?? [])]) {
        fn(event);
      }
    },
    listenerCount(type) {
      return (listeners.get(type) ?? []).length;
    },
    eventTypes() {
      return [...listeners.keys()];
    },
  };
}

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

describe("opfs_bridge file helpers", () => {
  it("openFile returns handle on success, null on NotFoundError when create=false, and rethrows other errors", async () => {
    const fakeHandle = { name: "db_state.json" };
    const okDir = { getFileHandle: async () => fakeHandle };
    assert.equal(await openFile(okDir, "db_state.json", false), fakeHandle);

    const missingDir = {
      getFileHandle: async () => {
        const err = new Error("missing");
        err.name = "NotFoundError";
        throw err;
      },
    };
    assert.equal(await openFile(missingDir, "missing.json", false), null);
    await assert.rejects(() => openFile(missingDir, "missing.json", true), {
      name: "NotFoundError",
    });

    const nullErrDir = {
      getFileHandle: async () => {
        throw null;
      },
    };
    await assert.rejects(() => openFile(nullErrDir, "bad.json", false));
  });

  it("readFile, writeFile, and appendFile preserve positional append semantics", async () => {
    let bytes = new Uint8Array();
    const events = [];
    const handle = {
      async getFile() {
        events.push("getFile");
        return {
          size: bytes.length,
          async arrayBuffer() {
            return bytes.slice().buffer;
          },
        };
      },
      async createWritable(opts) {
        events.push(`createWritable:${JSON.stringify(opts ?? {})}`);
        return {
          async write(arg) {
            if (arg instanceof Uint8Array) {
              bytes = new Uint8Array(arg);
            } else if (arg?.type === "write") {
              const out = new Uint8Array(arg.position + arg.data.length);
              out.set(bytes, 0);
              out.set(arg.data, arg.position);
              bytes = out;
            }
          },
          async close() {
            events.push("close");
          },
        };
      },
    };

    await writeFile(handle, new Uint8Array([1, 2, 3]));
    assert.deepEqual([...(await readFile(handle))], [1, 2, 3]);

    events.length = 0;
    await appendFile(handle, new Uint8Array([4, 5]));
    assert.deepEqual([...(await readFile(handle))], [1, 2, 3, 4, 5]);
    // Size must be read BEFORE createWritable({ keepExistingData: true }).
    assert.equal(events[0], "getFile");
    assert.equal(events[1], 'createWritable:{"keepExistingData":true}');
  });
});

describe("opfs_bridge registerAutoSave", () => {
  let prevDocument;
  let prevWindow;
  let mockDocument;
  let mockWindow;

  beforeEach(() => {
    prevDocument = globalThis.document;
    prevWindow = globalThis.window;
    mockDocument = createEventTarget();
    mockWindow = createEventTarget();
    globalThis.document = mockDocument;
    globalThis.window = mockWindow;
  });

  afterEach(() => {
    if (prevDocument === undefined) delete globalThis.document;
    else globalThis.document = prevDocument;
    if (prevWindow === undefined) delete globalThis.window;
    else globalThis.window = prevWindow;
  });

  it("registers visibilitychange and pagehide listeners and never uses beforeunload", () => {
    const db = { try_auto_save: async () => true };
    const unregister = registerAutoSave(db);

    assert.equal(mockDocument.listenerCount("visibilitychange"), 1);
    assert.equal(mockWindow.listenerCount("pagehide"), 1);
    assert.equal(mockWindow.listenerCount("beforeunload"), 0);
    assert.equal(mockDocument.listenerCount("beforeunload"), 0);

    unregisterAutoSave(unregister);
    assert.equal(mockDocument.listenerCount("visibilitychange"), 0);
    assert.equal(mockWindow.listenerCount("pagehide"), 0);
    // Idempotent second call
    unregisterAutoSave(unregister);
    unregisterAutoSave(undefined);
  });

  it("debounces visibilitychange when hidden and ignores visible", async () => {
    let calls = 0;
    const db = {
      try_auto_save: async () => {
        calls += 1;
        return true;
      },
    };
    const unregister = registerAutoSave(db, { debounceMs: 25 });

    mockDocument.visibilityState = "visible";
    mockDocument.dispatch("visibilitychange");
    await delay(45);
    assert.equal(calls, 0);

    mockDocument.visibilityState = "hidden";
    mockDocument.dispatch("visibilitychange");
    mockDocument.dispatch("visibilitychange");
    await delay(10);
    assert.equal(calls, 0, "must still be debouncing");
    await delay(35);
    assert.equal(calls, 1, "debounced events coalesce into one save");

    unregister();
  });

  it("pagehide cancels pending debounce, runs immediately, and resets isSaving for bfcache restore", async () => {
    let calls = 0;
    const db = {
      try_auto_save: async () => {
        calls += 1;
        return true;
      },
    };
    const unregister = registerAutoSave(db, { debounceMs: 60, pageHideTimeoutMs: 50 });

    mockDocument.visibilityState = "hidden";
    mockDocument.dispatch("visibilitychange");
    mockWindow.dispatch("pagehide");
    await delay(15);
    assert.equal(calls, 1, "pagehide saves immediately");

    // Wait past the original debounceMs to verify the timer was cancelled.
    await delay(80);
    assert.equal(calls, 1, "queued debounce timer must not fire after pagehide");

    // Simulate bfcache restore followed by another visibilitychange save.
    mockDocument.dispatch("visibilitychange");
    await delay(80);
    assert.equal(calls, 2, "isSaving must reset after pagehide so later saves still run");

    unregister();
  });

  it("pagehide handles rejections and slow saves exceeding timeout without leaking errors", async () => {
    let calls = 0;
    const db = {
      try_auto_save: async () => {
        calls += 1;
        if (calls === 1) {
          throw new Error("boom");
        }
        await delay(50);
        throw new Error("late boom");
      },
    };
    const unregister = registerAutoSave(db, { debounceMs: 20, pageHideTimeoutMs: 15 });

    mockWindow.dispatch("pagehide");
    await delay(30);
    assert.equal(calls, 1);

    mockWindow.dispatch("pagehide");
    await delay(75);
    assert.equal(calls, 2);

    unregister();
  });

  it("unregister cancels a pending visibilitychange debounce timer", async () => {
    let calls = 0;
    const db = {
      try_auto_save: async () => {
        calls += 1;
        return true;
      },
    };
    const unregister = registerAutoSave(db, { debounceMs: 25 });

    mockDocument.visibilityState = "hidden";
    mockDocument.dispatch("visibilitychange");
    unregister();
    await delay(45);
    assert.equal(calls, 0);
  });
});
