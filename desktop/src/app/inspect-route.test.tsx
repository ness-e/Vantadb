// P3-3: ?inspect= cold-start opens the record (full App render
// with a memory router, mocked backend record fetch).
import { describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import {
  createMemoryHistory,
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
} from "@tanstack/react-router";
import { cleanSearch } from "./routes";
import { Providers, createQueryClient } from "./providers";
import App from "../App";

vi.mock("../vanta", async (importOriginal) => {
  const mod = await importOriginal<typeof import("../vanta")>();
  return {
    ...mod,
    get: vi.fn(async (key: string, ns?: string) => ({
      id: key,
      namespace: ns ?? "default",
      text: "mocked record",
      metadata: {},
    })),
  };
});

import { get } from "../vanta";

describe("?inspect= cold start", () => {
  // Full-App render (router + connection state + lazy Inspector chunk):
  // slow under load, must not flake on the 5s default.
  it(
    "opens the fetched record in the Inspector",
    { timeout: 30000 },
    async () => {
    // jsdom has no matchMedia (App subscribes to OS theme moves in an effect).
    Object.defineProperty(window, "matchMedia", {
      value: () => ({
        matches: false,
        addEventListener: () => {},
        removeEventListener: () => {},
      }),
      writable: true,
    });
    function Probe() {
      return <App />;
    }
    const rootRoute = createRootRoute({
      component: Probe,
      validateSearch: (s: Record<string, unknown>) => cleanSearch(s),
    });
    const indexRoute = createRoute({
      getParentRoute: () => rootRoute,
      path: "/",
      component: Probe,
    });
    const router = createRouter({
      routeTree: rootRoute.addChildren([indexRoute]),
      history: createMemoryHistory({
        initialEntries: ["/?s=memorias&inspect=rutas-ns%2Frutas-k1"],
      }),
      search: { strict: true },
    });
    await router.load();
    render(
      <Providers client={createQueryClient()}>
        <RouterProvider router={router} />
      </Providers>,
    );
    await waitFor(() => expect(vi.mocked(get).mock.calls.length).toBeGreaterThan(0), {
      timeout: 8000,
    });
    expect(vi.mocked(get)).toHaveBeenCalledWith("rutas-k1", "rutas-ns");
    await waitFor(
      () =>
        expect(
          screen.queryByRole("complementary", { name: "Inspector de registro" }),
        ).not.toBeNull(),
      { timeout: 8000 },
    );
  });
});
