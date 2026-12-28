// Tauri-path tests for secrets.ts: keychain wrappers call `invoke`
// directly, so `mockIPC` with an in-memory map exercises the real code.
import { afterEach, describe, expect, it } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { secretDelete, secretGet, secretSet, supportsKeychain } from "./secrets";

afterEach(() => {
  clearMocks();
});

function mockKeychain() {
  const store = new Map<string, string>();
  mockIPC((cmd, payload) => {
    const args = payload as Record<string, unknown>;
    if (cmd === "vanta_secret_set") {
      store.set(args.alias as string, args.secret as string);
      return null;
    }
    if (cmd === "vanta_secret_get") {
      return store.get(args.alias as string) ?? null;
    }
    if (cmd === "vanta_secret_delete") {
      store.delete(args.alias as string);
      return null;
    }
  });
  return store;
}

describe("secrets Tauri path (mockIPC)", () => {
  it("supportsKeychain() is true under mocks", () => {
    mockKeychain();
    expect(supportsKeychain()).toBe(true);
  });

  it("round-trips set -> get -> delete -> get(null)", async () => {
    mockKeychain();
    const alias = "conn-token:profile-1";
    await secretSet(alias, "s3cr3t");
    await expect(secretGet(alias)).resolves.toBe("s3cr3t");
    await secretDelete(alias);
    await expect(secretGet(alias)).resolves.toBeNull();
  });

  it("aliases are independent keys", async () => {
    mockKeychain();
    await secretSet("conn-token:a", "tok-a");
    await secretSet("conn-token:b", "tok-b");
    await expect(secretGet("conn-token:a")).resolves.toBe("tok-a");
    await secretDelete("conn-token:a");
    await expect(secretGet("conn-token:a")).resolves.toBeNull();
    await expect(secretGet("conn-token:b")).resolves.toBe("tok-b");
  });
});
