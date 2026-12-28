// App config schema (P3-9 core): one versioned view over the fragmented
// localStorage stores, with export/import/reset.
//
// The five historical keys (vanta-theme, vanta.workspace.v1,
// vanta.connections.v1, vanta.embed.v1, favorites/history) keep working
// through their own stores — this module does NOT duplicate them. It reads
// the current values (snapshot), writes through the same stores (apply), and
// serializes the aggregate (export/import). Tokens NEVER serialize: the
// keychain is not portable and must never land in a file (C-1).
export const APP_CONFIG_VERSION = 1;

export interface AppConfigSnapshot {
  version: number;
  theme: string | null;
  workspace: unknown;
  connections: unknown;
  embed: unknown;
}

const THEME_KEY = "vanta-theme";
const WORKSPACE_KEY = "vanta.workspace.v1";
const CONNECTIONS_KEY = "vanta.connections.v1";
const EMBED_KEY = "vanta.embed.v1";

function readRaw(key: string): unknown {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as unknown) : null;
  } catch {
    return null;
  }
}

/** Current settings as one portable object. Connection tokens are stripped
 * (profiles keep every other field); absence of a store reads as null. */
export function snapshotConfig(): AppConfigSnapshot {
  let connections: unknown = readRaw(CONNECTIONS_KEY);
  if (connections && typeof connections === "object") {
    const c = connections as Record<string, unknown>;
    if (Array.isArray(c.profiles)) {
      c.profiles = (c.profiles as Record<string, unknown>[]).map((p) => {
        const { token: _dropped, ...rest } = p;
        void _dropped;
        return rest;
      });
    }
    connections = { ...c };
  }
  return {
    version: APP_CONFIG_VERSION,
    theme: (() => {
      try {
        return localStorage.getItem(THEME_KEY);
      } catch {
        return null;
      }
    })(),
    workspace: readRaw(WORKSPACE_KEY),
    connections,
    embed: readRaw(EMBED_KEY),
  };
}

export interface ApplyReport {
  applied: string[];
  skipped: string[];
}

/** Apply an exported snapshot through the live stores (page reload after
 * import is the caller's job — stores hydrate at construction). Unknown
 * future versions are refused, never half-applied. */
export function applyConfigSnapshot(snap: unknown): ApplyReport {
  const applied: string[] = [];
  const skipped: string[] = [];
  if (!snap || typeof snap !== "object") return { applied, skipped: ["invalid"] };
  const s = snap as Record<string, unknown>;
  if (s.version !== APP_CONFIG_VERSION) {
    return { applied, skipped: ["version"] };
  }
  const write = (key: string, value: unknown, name: string) => {
    if (value === undefined) {
      skipped.push(name);
      return;
    }
    try {
      localStorage.setItem(key, value === null ? "" : JSON.stringify(value));
      if (value === null) localStorage.removeItem(key);
      applied.push(name);
    } catch {
      skipped.push(name);
    }
  };
  if (typeof s.theme === "string" || s.theme === null) {
    try {
      if (s.theme === null) localStorage.removeItem(THEME_KEY);
      else localStorage.setItem(THEME_KEY, s.theme);
      applied.push("theme");
    } catch {
      skipped.push("theme");
    }
  } else skipped.push("theme");
  write(WORKSPACE_KEY, (s as Record<string, unknown>).workspace, "workspace");
  // Connections import through the same sanitize-on-read path as the store;
  // tokens are never part of a snapshot (snapshotConfig strips them).
  write(CONNECTIONS_KEY, (s as Record<string, unknown>).connections, "connections");
  write(EMBED_KEY, (s as Record<string, unknown>).embed, "embed");
  return { applied, skipped };
}

/** Remove every settings key (fresh-start state). Tokens in the OS keychain
 * are NOT touched — keychain cleanup stays explicit per profile. */
export function resetAllSettings(): void {
  for (const k of [THEME_KEY, WORKSPACE_KEY, CONNECTIONS_KEY, EMBED_KEY]) {
    try {
      localStorage.removeItem(k);
    } catch {
      // storage unavailable — nothing persisted anyway
    }
  }
}

export function serializeConfig(snap: AppConfigSnapshot): string {
  return JSON.stringify(snap, null, 2);
}

export function parseConfigFile(text: string): { ok: true; snapshot: unknown } | { ok: false; error: string } {
  try {
    return { ok: true, snapshot: JSON.parse(text) as unknown };
  } catch {
    return { ok: false, error: "not-json" };
  }
}
