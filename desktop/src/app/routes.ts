// Surface routes (P3-3, step 1): the URL is the state.
//
// Single-route tree for now: every destination lives in the search params of
// `/` (`?s=` surface, `?ns=` namespace scope, `?inspect=` open record,
// `?q=` global query). Restorable, shareable, back/forward works — without
// remounting the shell (per-surface PATHS arrive with the P3-5 AppShell,
// REDESIGN S2.2 stays the target).
//
// This module is PURE (no router import): the mapping, the search codec and
// the deep-link translation are unit-tested without a router instance.
import type { Surface } from "../components/layout/WorkspaceShell";
import type { VantaDeepLink } from "../vanta";

// Re-exported so app-level consumers never import the shell for types.
export type { Surface };

/** Every shell surface, for validating raw `?s=` / stored values. */
export const SURFACES: readonly Surface[] = [
  "resumen",
  "memorias",
  "papelera",
  "actividad",
  "retrieval",
  "indices",
  "consolidar",
  "iql",
  "espacio",
  "memoria",
  "proxy",
  "ajustes",
];

export function isSurface(v: unknown): v is Surface {
  return typeof v === "string" && (SURFACES as readonly string[]).includes(v);
}

/** Validated app search params (router `validateSearch` output shape). */
export interface AppSearch {
  s?: Surface;
  ns?: string;
  inspect?: string;
  q?: string;
}

/** Strip unknown keys and mistyped surfaces — the URL is user input.
 * Values are URI-decoded (the router serializes `/` as `%2F` on write but
 * does not decode it on read — without this, `?inspect=a%2Fb` never splits).
 * Malformed escapes drop the key instead of throwing. Re-encoding on the
 * next navigate round-trips losslessly. */
export function cleanSearch(raw: Record<string, unknown>): AppSearch {
  const out: AppSearch = {};
  if (isSurface(raw.s)) out.s = raw.s;
  const ns = decodeParam(raw.ns);
  if (ns) out.ns = ns;
  const inspect = decodeParam(raw.inspect);
  if (inspect) out.inspect = inspect;
  const q = decodeParam(raw.q);
  if (q) out.q = q;
  return out;
}

function decodeParam(v: unknown): string | undefined {
  if (typeof v !== "string" || !v) return undefined;
  try {
    return decodeURIComponent(v);
  } catch {
    return undefined;
  }
}

/** `ns/key` codec for `?inspect=`. Slashes inside keys are preserved (split
 * on the FIRST slash only — keys may legally contain `/`). */
export function parseInspect(v: string | undefined): { namespace: string; key: string } | null {
  if (!v) return null;
  const i = v.indexOf("/");
  if (i <= 0 || i === v.length - 1) return null;
  return { namespace: v.slice(0, i), key: v.slice(i + 1) };
}

export function formatInspect(namespace: string, key: string): string {
  return `${namespace}/${key}`;
}

/** `vanta://` deep link → route target (surface + search). The caller keeps
 * its fetch/notice behavior; this only decides WHERE. */
export function deepLinkToRoute(link: VantaDeepLink): { surface: Surface; search: AppSearch } {
  if (link.namespace && link.key) {
    return {
      surface: "memorias",
      search: {
        ns: link.namespace,
        inspect: formatInspect(link.namespace, link.key),
      },
    };
  }
  if (link.query) {
    return { surface: "retrieval", search: { q: link.query } };
  }
  if (link.namespace) {
    return { surface: "memorias", search: { ns: link.namespace } };
  }
  return { surface: "resumen", search: {} };
}
