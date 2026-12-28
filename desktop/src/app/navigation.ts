// Rail navigation model (P3-5): 7 destinations + pinned Settings.
//
// The 12 legacy surfaces are all reachable — grouped, never orphaned — until
// P4-P8 rebuild them as tabs (REDESIGN S3). Grouping is data, not markup:
// `NAV_GROUPS` is the single place that decides where a new surface goes.
// Labels resolve via i18n with ASCII fallbacks (the shell passes `lang`).
import type { Surface } from "./routes";

export interface NavGroup {
  /** Stable id for prefs/keys. */
  id: string;
  /** i18n key for the group header (fallback: English label). */
  labelKey: string;
  fallback: string;
  /** Clicking the header navigates here; children list the rest. */
  primary: Surface;
  secondaries: Surface[];
}

export const NAV_GROUPS: readonly NavGroup[] = [
  { id: "overview", labelKey: "nav.groupOverview", fallback: "Resumen", primary: "resumen", secondaries: [] },
  { id: "data", labelKey: "nav.groupData", fallback: "Datos", primary: "memorias", secondaries: ["papelera"] },
  { id: "search", labelKey: "nav.groupSearch", fallback: "Buscar", primary: "retrieval", secondaries: ["espacio"] },
  { id: "graph", labelKey: "nav.groupGraph", fallback: "Grafo", primary: "iql", secondaries: [] },
  { id: "memory", labelKey: "nav.groupMemory", fallback: "Recuerdos", primary: "memoria", secondaries: ["consolidar"] },
  { id: "agents", labelKey: "nav.groupAgents", fallback: "Agentes", primary: "proxy", secondaries: [] },
  { id: "health", labelKey: "nav.groupHealth", fallback: "Salud", primary: "indices", secondaries: ["actividad"] },
];

/** Settings lives pinned at the rail bottom, never inside a group. */
export const PINNED_SURFACE: Surface = "ajustes";

export function groupOf(surface: Surface): NavGroup | null {
  return (
    NAV_GROUPS.find((g) => g.primary === surface || g.secondaries.includes(surface)) ?? null
  );
}

/** Every surface in the group (primary first) — for active-state checks. */
export function groupSurfaces(g: NavGroup): Surface[] {
  return [g.primary, ...g.secondaries];
}
