// useSurfaceRoute against a memory-history router: surface derivation,
// replace-semantics navigation, and the inspect codec round-trip.
import { describe, expect, it } from "vitest";
import { act } from "@testing-library/react";
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router";
import { createRoot } from "react-dom/client";
import { cleanSearch } from "./routes";
import { useSurfaceRoute, type SurfaceRoute } from "./useSurfaceRoute";

function setup(initialSearch?: string) {
  let latest: SurfaceRoute | null = null;
  function Probe() {
    latest = useSurfaceRoute();
    return null;
  }
  const rootRoute = createRootRoute({
    validateSearch: (s: Record<string, unknown>) => cleanSearch(s),
  });
  const indexRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: "/",
    component: Probe,
  });
  const router = createRouter({
    routeTree: rootRoute.addChildren([indexRoute]),
    history: createMemoryHistory({ initialEntries: [`/${initialSearch ?? ""}`] }),
    // Same as production (router.tsx): validated search in state.
    search: { strict: true },
  });
  const div = document.createElement("div");
  document.body.appendChild(div);
  const root = createRoot(div);
  const current = () => {
    if (!latest) throw new Error("probe never rendered");
    return latest;
  };
  return {
    router,
    current,
    mount: () => {
      act(() => {
        root.render(<RouterProvider router={router} />);
      });
    },
    unmount: () => {
      act(() => {
        root.unmount();
      });
      div.remove();
    },
  };
}

describe("useSurfaceRoute", () => {
  it("derives resumen without params and navigates with replace semantics", async () => {
    const t = setup();
    t.mount();
    await t.router.load();
    expect(t.current().surface).toBe("resumen");

    await act(async () => {
      t.current().goSurface("retrieval", { q: "hola" });
    });
    expect(t.current().surface).toBe("retrieval");
    expect(t.current().search.q).toBe("hola");

    // Navigating surfaces drops stale q/inspect (replace, never merge).
    await act(async () => {
      t.current().goSurface("memorias");
    });
    expect(t.current().surface).toBe("memorias");
    expect(t.current().search.q).toBeUndefined();
    expect(t.current().search.inspect).toBeUndefined();
    t.unmount();
  });

  it("setInspect/clearInspect round-trip with replace", async () => {
    const t = setup();
    t.mount();
    await t.router.load();

    await act(async () => {
      t.current().setInspect("docs", "a/b");
    });
    expect(t.current().inspect).toEqual({ namespace: "docs", key: "a/b" });

    await act(async () => {
      t.current().clearInspect();
    });
    expect(t.current().inspect).toBeNull();
    t.unmount();
  });

  it("invalid ?s= falls back instead of crashing", async () => {
    const t = setup("?s=overview");
    t.mount();
    await t.router.load();
    // validateSearch strips the unknown surface → resumen fallback.
    expect(t.current().surface).toBe("resumen");
    t.unmount();
  });
});
