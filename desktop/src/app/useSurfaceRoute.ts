// useSurfaceRoute (P3-3): the shell's URL contract.
//
// - `surface`: URL `?s=` wins; else the persisted workspace preference
//   (back-compat: e2e + bookmarks that seed localStorage); else "resumen".
// - `goSurface(s, extra)`: REPLACES the search with `{s}` + explicit extras.
//   Stale `?inspect=`/`?q=` never leak across surfaces (a dangling ?inspect=
//   would re-fetch on every render of the target surface).
// - `setInspect`/`clearInspect`: selection sync with replace (selection is
//   not history). Other params are preserved.
// - `search`: the validated search object for `?ns=` scope consumers.
import { useCallback } from "react";
import { getRouteApi, useNavigate } from "@tanstack/react-router";
import { workspacePrefs } from "../store/preferences";
import {
  isSurface,
  parseInspect,
  deepLinkToRoute,
  type AppSearch,
  type Surface,
} from "./routes";

// Re-export for consumers that only need the types + deep-link mapping.
export type { AppSearch, Surface };
export { deepLinkToRoute };

const rootApi = getRouteApi("__root__");

export interface SurfaceRoute {
  surface: Surface;
  search: AppSearch;
  inspect: { namespace: string; key: string } | null;
  goSurface: (s: Surface, extra?: { ns?: string; q?: string }, opts?: { replace?: boolean }) => void;
  setInspect: (namespace: string, key: string) => void;
  clearInspect: () => void;
  patchSearch: (patch: Partial<AppSearch>, opts?: { replace?: boolean }) => void;
}

export function useSurfaceRoute(): SurfaceRoute {
  // Scoped to the single route: `to: "/"` makes the object search form
  // typable (without `to` only `true`/reducers are accepted).
  const navigate = useNavigate({ from: "/" });
  const search = rootApi.useSearch();

  const prefs = workspacePrefs.get();
  // Defense in depth: strict mode validates, but the shell never trusts `s`
  // blindly — an unknown surface falls back instead of crashing render.
  const surface: Surface = isSurface(search.s)
    ? search.s
    : isSurface(prefs.surface)
      ? prefs.surface
      : "resumen";

  // Stable across renders (no search dep): REPLACE semantics, never merge.
  // Every call pins `to: "/"` (single-route tree) so the object form stays
  // typable and navigations never escape the route.
  const goSurface = useCallback(
    (s: Surface, extra?: { ns?: string; q?: string }, opts?: { replace?: boolean }) => {
      const next: AppSearch = { s };
      if (extra?.ns) next.ns = extra.ns;
      if (extra?.q) next.q = extra.q;
      void navigate({ to: "/", search: next, replace: opts?.replace ?? false });
    },
    [navigate],
  );

  // NOTE: no updater-function form — this router version types `search`
  // reducers as unusable here, so selection patches merge explicitly over
  // the current search instead.
  const setInspect = useCallback(
    (namespace: string, key: string) => {
      void navigate({
        to: "/",
        search: { ...search, inspect: `${namespace}/${key}` },
        replace: true,
      });
    },
    [navigate, search],
  );

  const clearInspect = useCallback(() => {
    const next: AppSearch = { ...search };
    delete next.inspect;
    void navigate({ to: "/", search: next, replace: true });
  }, [navigate, search]);

  // Merge-patch for independent params (?q= from the topbar): preserves the
  // surface and everything else. `undefined` values delete the key.
  // Default replace (typing searches are not history).
  const patchSearch = useCallback(
    (patch: Partial<AppSearch>, opts?: { replace?: boolean }) => {
      const next: AppSearch = { ...search };
      for (const k of Object.keys(patch) as Array<keyof AppSearch>) {
        const v = patch[k];
        if (v === undefined) delete next[k];
        else (next[k] as string) = v;
      }
      void navigate({ to: "/", search: next, replace: opts?.replace ?? true });
    },
    [navigate, search],
  );

  return { surface, search, inspect: parseInspect(search.inspect), goSurface, setInspect, clearInspect, patchSearch };
}
