// Router tree (P3-3, step 1): single root route rendering App.
//
// The surface travels in validated search params (`?s=` + `?ns=`/`?inspect=`/
// `?q=`), so the shell never remounts on navigation — connection state,
// notices and theme survive back/forward. Per-surface PATHS arrive with the
// P3-5 AppShell (REDESIGN S2.2 stays the target); the URL contract (restorable
// + shareable) holds from this step.
import { createRootRoute, createRouter } from "@tanstack/react-router";
import App from "../App";
import { cleanSearch } from "./routes";

const rootRoute = createRootRoute({
  component: App,
  validateSearch: (search: Record<string, unknown>) => cleanSearch(search),
});

export const routeTree = rootRoute;

export const router = createRouter({
  routeTree,
  // Strict search: `useSearch()` returns the VALIDATED object, not the raw
  // URL params. Without this, `validateSearch` runs but its output is
  // discarded for state (verified 2026-10-30: raw `?s=overview` flowed
  // through). Consumers still re-validate (defense in depth).
  search: { strict: true },
  // The web build is served under /dashboard/ (vite.config.ts base); Tauri
  // and vite dev serve at /. Without basepath the web build matches nothing.
  basepath: import.meta.env.BASE_URL.replace(/\/$/, "") || "/",
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
