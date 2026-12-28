// useNamespaceCounts: stats path, list fallback, empty on double failure.
import { describe, expect, it, vi } from "vitest";
import { renderHook, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { useNamespaceCounts } from "./useNamespaceCounts";

vi.mock("../../vanta", () => ({
  namespaceStats: vi.fn(),
  list: vi.fn(),
}));

import { list, namespaceStats } from "../../vanta";

const mockedStats = vi.mocked(namespaceStats);
const mockedList = vi.mocked(list);

function wrapper() {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  return function Wrap({ children }: { children: ReactNode }) {
    return <QueryClientProvider client={client}>{children}</QueryClientProvider>;
  };
}

describe("useNamespaceCounts", () => {
  it("returns stats sorted desc", async () => {
    mockedStats.mockResolvedValueOnce({ b: { count: 2 }, a: { count: 9 } } as never);
    const { result } = renderHook(() => useNamespaceCounts(true, 0), { wrapper: wrapper() });
    await waitFor(() => expect(result.current).toEqual([{ name: "a", count: 9 }, { name: "b", count: 2 }]));
    expect(mockedList).not.toHaveBeenCalled();
  });

  it("falls back to client-side counts when stats reject", async () => {
    mockedStats.mockRejectedValueOnce(new Error("no stats"));
    mockedList.mockResolvedValueOnce([
      { namespace: "x" },
      { namespace: "x" },
      { namespace: "y" },
    ] as never);
    const { result } = renderHook(() => useNamespaceCounts(true, 0), { wrapper: wrapper() });
    await waitFor(() =>
      expect(result.current).toEqual([{ name: "x", count: 2 }, { name: "y", count: 1 }]),
    );
  });

  it("returns [] when both fail, and [] when inactive without fetching", async () => {
    mockedStats.mockRejectedValueOnce(new Error("down"));
    mockedList.mockRejectedValueOnce(new Error("down"));
    const { result } = renderHook(() => useNamespaceCounts(true, 0), { wrapper: wrapper() });
    await waitFor(() => expect(result.current).toEqual([]));

    mockedStats.mockClear();
    mockedList.mockClear();
    const { result: inactive } = renderHook(() => useNamespaceCounts(false, 0), {
      wrapper: wrapper(),
    });
    expect(inactive.current).toEqual([]);
    expect(mockedStats).not.toHaveBeenCalled();
    expect(mockedList).not.toHaveBeenCalled();
  });
});
