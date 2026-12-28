// App providers (P3-4): QueryClient with desktop-sane defaults.
//
// - staleTime 30s / gcTime 5min: metrics + namespace stats poll on their own
//   timers; the cache absorbs re-renders, not refetches.
// - retry 1: the backend is local — a second failure is signal, not noise.
// - refetchOnWindowFocus false: returning to the window must never shuffle
//   the grid under the user's hands; refresh is always explicit.
// - No global onError handler: every query site owns its error UI (banner,
//   inline, toast) — a global toast would double-report.
import type { ReactNode } from "react";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";

export function createQueryClient(): QueryClient {
  return new QueryClient({
    defaultOptions: {
      queries: {
        staleTime: 30_000,
        gcTime: 5 * 60_000,
        retry: 1,
        refetchOnWindowFocus: false,
      },
    },
  });
}

/** Test seam: pass `client` to isolate caches between tests. */
export function Providers({
  children,
  client,
}: {
  children: ReactNode;
  client?: QueryClient;
}): ReactNode {
  const resolved = client ?? createQueryClient();
  return <QueryClientProvider client={resolved}>{children}</QueryClientProvider>;
}
