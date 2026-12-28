// Keychain-backed token storage (Batch B4): Bearer tokens for server
// profiles live in the OS credential store (Rust `vanta_secret_*` commands
// backed by `keyring`, service `com.vantadb.desktop`) instead of
// `localStorage["vanta.connections.v1"]`. Outside Tauri the wrappers throw
// (callers keep the legacy in-profile token); the pure helpers below are
// UI-agnostic and fully unit-tested.
import { invoke } from "@tauri-apps/api/core";
import type { ConnectionsPrefs } from "../store/connections";

/** True inside the Tauri WebView, where the keychain commands exist. */
export function supportsKeychain(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** Keychain alias for a connection profile's Bearer token. */
export function tokenAliasFor(profileId: string): string {
  return `conn-token:${profileId}`;
}

export async function secretSet(alias: string, secret: string): Promise<void> {
  if (!supportsKeychain()) {
    throw new Error("[vanta] secretSet: keychain unavailable outside Tauri");
  }
  await invoke("vanta_secret_set", { alias, secret });
}

export async function secretGet(alias: string): Promise<string | null> {
  if (!supportsKeychain()) {
    throw new Error("[vanta] secretGet: keychain unavailable outside Tauri");
  }
  return await invoke<string | null>("vanta_secret_get", { alias });
}

export async function secretDelete(alias: string): Promise<void> {
  if (!supportsKeychain()) {
    throw new Error("[vanta] secretDelete: keychain unavailable outside Tauri");
  }
  await invoke("vanta_secret_delete", { alias });
}

/** Pure: collect `profileId -> token` for every profile carrying a token. */
export function extractTokens(prefs: ConnectionsPrefs): Record<string, string> {
  const out: Record<string, string> = {};
  for (const p of prefs.profiles ?? []) {
    if (p.token) out[p.id] = p.token;
  }
  return out;
}

/** Pure: copy of `prefs` with every profile token removed, plus the list of
 * `{alias, token}` pairs to persist (aliases via `aliasFor`, defaulting to
 * the `conn-token:<profileId>` scheme Settings uses). */
export function stripTokens(
  prefs: ConnectionsPrefs,
  aliasFor: (profileId: string) => string = tokenAliasFor,
): { prefs: ConnectionsPrefs; moved: Array<{ alias: string; token: string }> } {
  const moved: Array<{ alias: string; token: string }> = [];
  const profiles = (prefs.profiles ?? []).map((p) => {
    if (!p.token) return p;
    moved.push({ alias: aliasFor(p.id), token: p.token });
    const { token: _dropped, ...rest } = p;
    void _dropped;
    return rest;
  });
  return { prefs: { ...prefs, profiles }, moved };
}
