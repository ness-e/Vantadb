// useNamespaceCounts, ported to TanStack Query (P3-4 data-layer proof).
//
// Same contract as the hook it replaces inside WorkspaceShell: real counts
// from `namespaceStats()` (VS-CORE-02), client-side fallback from
// `list({limit: 500})` only when the backend lacks stats. Sorted desc.
// The `refresh` counter forces re-fetch after namespace CRUD (DESKTOP-32).
import { useQuery } from "@tanstack/react-query";
import { list, namespaceStats, type MemoryRecord, type NamespaceStatsMap } from "../../vanta";

export interface NamespaceCount {
  name: string;
  count: number;
}

function fromStats(stats: NamespaceStatsMap): NamespaceCount[] {
  return Object.entries(stats)
    .map(([name, s]) => ({ name, count: Number(s.count) }))
    .sort((a, b) => b.count - a.count);
}

function fromList(records: MemoryRecord[]): NamespaceCount[] {
  const counts = new Map<string, number>();
  for (const r of records) {
    counts.set(r.namespace, (counts.get(r.namespace) ?? 0) + 1);
  }
  return [...counts.entries()]
    .map(([name, count]) => ({ name, count }))
    .sort((a, b) => b.count - a.count);
}

export function useNamespaceCounts(active: boolean, refresh: number): NamespaceCount[] {
  const { data } = useQuery({
    queryKey: ["namespaces", active, refresh],
    enabled: active,
    queryFn: async (): Promise<NamespaceCount[]> => {
      try {
        return fromStats(await namespaceStats());
      } catch {
        // Transport without stats (or transient error) → local count.
        try {
          return fromList(await list({ limit: 500 }));
        } catch {
          return [];
        }
      }
    },
  });
  return data ?? [];
}
