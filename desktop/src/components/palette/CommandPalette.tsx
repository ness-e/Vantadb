// Command palette v2 (P3-7): Ctrl+K global command menu, cmdk ^1.1.
//
// Grupos por destino (datos de NAV_GROUPS — `navigation.ts`, misma fuente que
// el rail P3-5) + Acciones + Registros (búsqueda viva con debounce sobre
// `search()`) + Recientes primero (localStorage propio) + `?` mapa de atajos
// (REDESIGN §6.1). Teclado: ↑↓/Enter los resuelve cmdk nativo, Esc cierra
// (listener propio + Radix).
//
// Destinos navegan por onNavigate (el shell escribe la URL — `routes.ts` —
// así cada destino es deep-linkeable: `?s=`; un registro es
// `?ns=&inspect=ns/key`, formato que `deepLinkToRoute` traduce desde
// `vanta://ns/key`). Si el shell pasa onOpenRecord se abre el registro
// directo; si no, fallback a onSearch("ns/key") — la firma vieja sigue
// funcionando sin tocar WorkspaceShell.
//
// Evolución A: dialog `panel-flat` + `shadow-overlay`, sin `border-4`, sin
// sombras globales, overlines con `label-tech`, datos en sans (sin Anton).
import { ReactNode, useEffect, useRef, useState } from "react";
import { Command, useCommandState } from "cmdk";
import {
  ArrowDownToLine,
  Asterisk,
  FileText,
  History,
  Moon,
  Search,
  Settings,
  Sun,
  Trash2,
} from "lucide-react";
import { list, search as vantaSearch, vantaErrorMessage, type SearchResult } from "../../vanta";
import { NAV_GROUPS, PINNED_SURFACE } from "../../app/navigation";
import type { Favorite } from "../../store/favorites";
import { tp, tt, type DesktopLang } from "../../i18n";
import { connectionPrefs } from "../../store/connections";

// DESKTOP-34: todas las superficies del shell — mismo union que WorkspaceShell
// Surface (duplicado a propósito: importarlo crearía un ciclo con el lazy).
// H-02: `memoria` (DESKTOP-37) y `proxy` (DESKTOP-38) faltaban — palette
// desincronizada del sidebar.
export type PaletteSurface =
  | "resumen"
  | "memorias"
  | "papelera"
  | "actividad"
  | "retrieval"
  | "indices"
  | "consolidar"
  | "iql"
  | "espacio"
  | "memoria"
  | "proxy"
  | "ajustes";

export interface NamespaceOption {
  name: string;
  count: number;
}

interface CommandPaletteProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Namespaces vistos en el sidebar (counts client-side, VS-CORE-02 luego). */
  namespaces: NamespaceOption[];
  dark: boolean;
  activeConnection: string | null;
  onNavigate: (surface: PaletteSurface) => void;
  /** q vacío → foco en la búsqueda global; con texto → MEMORIAS + search(). */
  onSearch: (q: string) => void;
  onToggleTheme: () => void;
  /** Hook VS-08: store de undo/papelera (si aún no existe, stub con notice). */
  onUndo?: () => void;
  /** Hook VS-08: soft-delete con papelera (si aún no existe, stub con notice). */
  onDelete?: () => void;
  /** P3-7: abrir registro directo (Inspector). Sin él → onSearch("ns/key"). */
  onOpenRecord?: (namespace: string, key: string) => void;
  onError: (msg: string) => void;
  /** VS-17: favoritos persistidos — grupo FAVORITOS. */
  favorites: Favorite[];
  /** VS-17: abrir un favorito (key → Inspector; namespace → MEMORIAS). */
  onOpenFavorite: (fav: Favorite) => void;
  /** VS-17: historial de búsquedas re-ejecutables — grupo HISTORIAL. */
  history: string[];
  onClearHistory: () => void;
  /** H-02: la surface PROXY solo existe cuando el proxy está configurado
   * (mismo gate que el botón del sidebar en WorkspaceShell). */
  proxyConfigured?: boolean;
  lang?: DesktopLang;
}

/** P3-7: recientes de la palette (destinos + registros + acciones),
 * primero en la lista con query vacía. Store aparte del historial de
 * búsqueda (VS-17): esto es "a dónde volví", no "qué busqué". */
export interface PaletteRecent {
  kind: "surface" | "record" | "action";
  label: string;
  surface?: PaletteSurface;
  ns?: string;
  key?: string;
  action?: string;
}

export const PALETTE_RECENTS_KEY = "vanta.palette-recents.v1";
const MAX_RECENTS = 8;

function memStorage(): Storage | null {
  try {
    return typeof localStorage !== "undefined" ? localStorage : null;
  } catch {
    return null;
  }
}

function recentId(r: PaletteRecent): string {
  if (r.kind === "surface") return `s:${r.surface}`;
  if (r.kind === "record") return `r:${r.ns}/${r.key}`;
  return `a:${r.action}`;
}

export function readPaletteRecents(storage: Storage | null = memStorage()): PaletteRecent[] {
  if (!storage) return [];
  try {
    const raw = storage.getItem(PALETTE_RECENTS_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (e): e is PaletteRecent =>
          typeof e === "object" &&
          e !== null &&
          ((e as PaletteRecent).kind === "surface" ||
            (e as PaletteRecent).kind === "record" ||
            (e as PaletteRecent).kind === "action") &&
          typeof (e as PaletteRecent).label === "string",
      )
      .slice(0, MAX_RECENTS);
  } catch {
    return [];
  }
}

export function pushPaletteRecent(
  entry: PaletteRecent,
  storage: Storage | null = memStorage(),
): PaletteRecent[] {
  const next = [entry, ...readPaletteRecents(storage).filter((r) => recentId(r) !== recentId(entry))].slice(
    0,
    MAX_RECENTS,
  );
  if (storage) {
    try {
      storage.setItem(PALETTE_RECENTS_KEY, JSON.stringify(next));
    } catch {
      // sin persistencia → solo sesión
    }
  }
  return next;
}

/** Etiquetas de destino (identidad de navegación, literales) + keywords ES/EN. */
const SURFACE_META: Record<PaletteSurface, { label: string; keywords: string[] }> = {
  resumen: { label: "RESUMEN", keywords: ["resumen", "overview", "inicio", "home"] },
  memorias: { label: "MEMORIAS", keywords: ["memorias", "memories", "grid", "registros", "datos"] },
  papelera: { label: "PAPELERA", keywords: ["papelera", "trash", "borrados", "restaurar"] },
  actividad: { label: "ACTIVIDAD", keywords: ["actividad", "activity", "timeline", "auditoría"] },
  retrieval: { label: "BÚSQUEDA", keywords: ["retrieval", "búsqueda", "busqueda", "search", "híbrida"] },
  indices: { label: "ÍNDICES", keywords: ["índices", "indices", "indexes", "hnsw", "bm25"] },
  consolidar: { label: "CONSOLIDAR", keywords: ["consolidar", "duplicados", "superseded", "merge"] },
  iql: { label: "IQL", keywords: ["iql", "query", "grafo", "graph"] },
  espacio: { label: "ESPACIO", keywords: ["espacio", "space", "embeddings", "scatterplot"] },
  memoria: { label: "MEMORIA", keywords: ["memoria", "memory", "contexto", "heat", "skills", "escenas"] },
  proxy: { label: "PROXY", keywords: ["proxy", "dashboard", "write-back", "rate-limit"] },
  ajustes: { label: "AJUSTES", keywords: ["ajustes", "settings", "perfil", "idioma", "language"] },
};

/** Mapa de atajos (REDESIGN §6.1 + bindings reales del shell): [teclas, fallback ES]. */
const SHORTCUT_ROWS: Array<[string, string]> = [
  ["Ctrl/⌘+K", "Paleta de comandos (abrir/cerrar)"],
  ["↑ ↓", "Moverse entre resultados"],
  ["Enter", "Abrir el resultado marcado"],
  ["Esc", "Cerrar (palette → drawer → tab)"],
  ["?", "Este mapa de atajos"],
  ["Alt+B · Alt+E · Alt+D · Alt+T · Alt+U", "Buscar · exportar · borrar · tema · deshacer (con la palette abierta)"],
  ["Ctrl+Z", "Deshacer (papelera)"],
  ["Ctrl+,", "Ir a AJUSTES"],
  ["Alt+T", "Cambiar tema claro/oscuro"],
  ["F1 · F2", "Ayuda general · ayuda proxy/ajustes"],
];

const LIVE_DEBOUNCE_MS = 200;

/** Export Fase 0: JSONL de los primeros 500 registros vía list() (el bridge no
 * expone export_namespace todavía — VS-CORE-04 en Fase 2). */
async function downloadRecordsJsonl(): Promise<void> {
  const records = await list({ limit: 500 });
  const blob = new Blob([records.map((r) => JSON.stringify(r)).join("\n")], {
    type: "application/x-ndjson",
  });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = `vanta-export-${new Date().toISOString().replace(/[:.]/g, "-")}.jsonl`;
  a.click();
  URL.revokeObjectURL(url);
}

function PaletteItem({
  value,
  kbd,
  keywords,
  onSelect,
  children,
}: {
  value: string;
  kbd?: string;
  keywords?: string[];
  onSelect: () => void;
  children: ReactNode;
}) {
  return (
    <Command.Item value={value} keywords={keywords} onSelect={onSelect}>
      {children}
      {kbd && <kbd>{kbd}</kbd>}
    </Command.Item>
  );
}

/** Fallback cuando ningún comando matchea: busca la key/query tipeada. */
function SearchKeyFallback({
  onSearch,
  lang,
}: {
  onSearch: (q: string) => void;
  lang: DesktopLang;
}) {
  const search = useCommandState((s) => s.search);
  const q = search.trim();
  return (
    <Command.Item
      value={`buscar-key:${search}`}
      keywords={["buscar", "key", "search", "query"]}
      onSelect={() => {
        if (q) onSearch(q);
      }}
    >
      <Search
        className="mr-1 inline h-3.5 w-3.5 align-[-2px]"
        strokeWidth={2.5}
        aria-hidden="true"
      />{" "}
      {tp(lang, "palette.searchKey", 'Buscar key "{q}"…', { q: search })}
    </Command.Item>
  );
}

export default function CommandPalette({
  open,
  onOpenChange,
  namespaces,
  dark,
  activeConnection,
  onNavigate,
  onSearch,
  onToggleTheme,
  onUndo,
  onDelete,
  onOpenRecord,
  onError,
  favorites,
  onOpenFavorite,
  history,
  onClearHistory,
  proxyConfigured = false,
  lang = connectionPrefs.get().lang ?? "es",
}: CommandPaletteProps) {
  // Query controlada: sostiene el modo `?` (mapa de atajos) y el debounce vivo.
  const [q, setQ] = useState("");
  // P3-7: resultados vivos de records (debounce) + estado de carga.
  const [live, setLive] = useState<SearchResult[] | null>(null);
  const [liveSearching, setLiveSearching] = useState(false);
  const liveToken = useRef(0);
  // P3-7: recientes primero (se refrescan al abrir).
  const [recents, setRecents] = useState<PaletteRecent[]>(() => readPaletteRecents());

  useEffect(() => {
    if (open) {
      setQ("");
      setLive(null);
      setLiveSearching(false);
      setRecents(readPaletteRecents());
    }
  }, [open ]);

  // P3-7: búsqueda viva con debounce — solo con query real (vacía o `?` la salta).
  useEffect(() => {
    const trimmed = q.trim();
    if (!open || trimmed === "" || trimmed.startsWith("?")) {
      setLive(null);
      setLiveSearching(false);
      return;
    }
    setLiveSearching(true);
    const token = ++liveToken.current;
    const t = setTimeout(() => {
      void vantaSearch({ query: trimmed, top_k: 8 })
        .then((hits) => {
          if (liveToken.current === token) setLive(hits);
        })
        .catch((err) => {
          if (liveToken.current === token) {
            setLive([]);
            onError(vantaErrorMessage(err));
          }
        })
        .finally(() => {
          if (liveToken.current === token) setLiveSearching(false);
        });
    }, LIVE_DEBOUNCE_MS);
    return () => clearTimeout(t);
  }, [q, open, onError]);

  // Atajos in-palette (Alt+…): se disparan solo mientras la palette está
  // montada. Alt+letra no inserta texto en el input → sin conflicto con typing.
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      // Guard: el chunk queda montado con la palette cerrada — sin este check,
      // Alt+D borraba y Alt+E exportaba fuera del contexto visual (auditoría P2).
      if (!open) return;
      if (e.key === "Escape") {
        e.preventDefault();
        onOpenChange(false);
        return;
      }
      if (!e.altKey) return;
      const k = e.key.toLowerCase();
      const close = (fn: () => void) => {
        fn();
        onOpenChange(false);
      };
      if (k === "e") {
        e.preventDefault();
        pushPaletteRecent({ kind: "action", action: "exportar", label: "Exportar memorias (.jsonl)" });
        setRecents(readPaletteRecents());
        close(() => {
          downloadRecordsJsonl().catch((err) => onError(vantaErrorMessage(err)));
        });
      } else if (k === "t") {
        e.preventDefault();
        pushPaletteRecent({ kind: "action", action: "tema", label: "Tema claro/oscuro" });
        setRecents(readPaletteRecents());
        close(onToggleTheme);
      } else if (k === "b") {
        e.preventDefault();
        close(() => onSearch(""));
      } else if (k === "d") {
        e.preventDefault();
        close(() => onDelete?.());
      } else if (k === "u") {
        e.preventDefault();
        close(() => onUndo?.());
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onOpenChange, onSearch, onToggleTheme, onUndo, onDelete, onError]);

  const showShortcuts = q.trim().startsWith("?");

  const goSurface = (s: PaletteSurface) => {
    setRecents(pushPaletteRecent({ kind: "surface", surface: s, label: SURFACE_META[s].label }));
    onNavigate(s);
    onOpenChange(false);
  };

  const openRecord = (ns: string, key: string) => {
    setRecents(pushPaletteRecent({ kind: "record", ns, key, label: `${ns}/${key}` }));
    if (onOpenRecord) onOpenRecord(ns, key);
    else onSearch(`${ns}/${key}`);
    onOpenChange(false);
  };

  const runAction = (id: "buscar" | "exportar" | "borrar" | "undo" | "tema", label: string) => {
    setRecents(pushPaletteRecent({ kind: "action", action: id, label }));
    if (id === "buscar") {
      onSearch("");
      onOpenChange(false);
    } else if (id === "exportar") {
      downloadRecordsJsonl()
        .catch((err) => onError(vantaErrorMessage(err)))
        .finally(() => onOpenChange(false));
    } else if (id === "borrar") {
      onDelete?.();
      onOpenChange(false);
    } else if (id === "undo") {
      onUndo?.();
      onOpenChange(false);
    } else {
      onToggleTheme();
      onOpenChange(false);
    }
  };

  const runRecent = (r: PaletteRecent) => {
    if (r.kind === "surface" && r.surface) goSurface(r.surface);
    else if (r.kind === "record" && r.ns && r.key) openRecord(r.ns, r.key);
    else if (r.kind === "action" && r.action) {
      const id = r.action as "buscar" | "exportar" | "borrar" | "undo" | "tema";
      if (["buscar", "exportar", "borrar", "undo", "tema"].includes(id)) runAction(id, r.label);
      else onOpenChange(false);
    }
  };

  const visibleGroups = NAV_GROUPS.map((g) => ({
    heading: tt(lang, g.labelKey, g.fallback),
    surfaces: [g.primary, ...g.secondaries].filter(
      (s): s is PaletteSurface => s !== PINNED_SURFACE && (s !== "proxy" || proxyConfigured),
    ),
  })).filter((g) => g.surfaces.length > 0);
  const pinnedVisible = PINNED_SURFACE !== "proxy" || proxyConfigured;

  return (
    <>
      <Command.Dialog
        open={open}
        onOpenChange={onOpenChange}
        label={tt(lang, "palette.label", "Comandos de Vanta Studio")}
        overlayClassName="vcmd-overlay"
        contentClassName="vcmd-dialog panel-flat shadow-overlay"
        // `?` muestra el mapa: sin este filtro cmdk vaciaría la lista (ningún
        // item matchea "?") y el Empty taparía los atajos. ↑↓/Enter/Esc: cmdk
        // nativo (navegación/selección) + Esc propio (cierra) en el efecto.
        filter={showShortcuts ? () => 1 : undefined}
      >
        <Command.Input
          value={q}
          onValueChange={setQ}
          placeholder={tt(lang, "palette.inputPh", "Escribí un comando o buscá una key… (? atajos)")}
        />
        <Command.List>
          {showShortcuts ? (
            <Command.Group heading={tt(lang, "palette.shortcutsGroup", "Atajos de teclado (?)")}>
              {SHORTCUT_ROWS.map(([keys, desc]) => (
                <Command.Item key={keys} value={`sc:${keys}`} keywords={["atajo", "shortcut", "teclado", keys, desc]} disabled>
                  <kbd>{keys}</kbd>
                  <span className="vcmd-row">{desc}</span>
                </Command.Item>
              ))}
            </Command.Group>
          ) : (
            <>
              <Command.Empty>
                <SearchKeyFallback lang={lang} onSearch={(qq) => { onSearch(qq); onOpenChange(false); }} />
              </Command.Empty>

              {/* P3-7: recientes primero (query vacía). */}
              {q.trim() === "" && recents.length > 0 && (
                <Command.Group heading={tt(lang, "palette.recentGroup", "Recientes")}>
                  {recents.map((r) => (
                    <PaletteItem
                      key={recentId(r)}
                      value={`recent:${recentId(r)}`}
                      keywords={["reciente", "recent", "último", r.label]}
                      onSelect={() => runRecent(r)}
                    >
                      <History
                        className="mr-1 inline h-3.5 w-3.5 align-[-2px]"
                        strokeWidth={2.5}
                        aria-hidden="true"
                      />{" "}
                      <span className="vcmd-row">↺ {r.label}</span>
                    </PaletteItem>
                  ))}
                </Command.Group>
              )}

              {/* P3-7: registros vivos (debounce) — antes que destinos cuando hay query. */}
              {q.trim() !== "" && (liveSearching || (live && live.length > 0)) && (
                <Command.Group
                  heading={
                    liveSearching
                      ? tt(lang, "palette.recordsSearching", "Registros · buscando…")
                      : tt(lang, "palette.recordsGroup", "Registros")
                  }
                >
                  {(live ?? []).map((h) => (
                    <PaletteItem
                      key={`${h.namespace}/${h.id}`}
                      value={`rec:${h.namespace}/${h.id}`}
                      keywords={[q.trim(), h.namespace, h.id, h.text.slice(0, 80)]}
                      onSelect={() => openRecord(h.namespace, h.id)}
                    >
                      <FileText
                        className="mr-1 inline h-3.5 w-3.5 shrink-0 align-[-2px]"
                        strokeWidth={2.5}
                        aria-hidden="true"
                      />{" "}
                      <span className="vcmd-row">
                        {h.namespace}/{h.id}
                        <span className="vcmd-sub">{h.text.slice(0, 80)}</span>
                      </span>
                    </PaletteItem>
                  ))}
                </Command.Group>
              )}

              {visibleGroups.map((g) => (
                <Command.Group key={g.heading} heading={g.heading}>
                  {g.surfaces.map((s) => (
                    <PaletteItem
                      key={s}
                      value={`nav:${s}`}
                      keywords={[s, SURFACE_META[s].label.toLowerCase(), ...SURFACE_META[s].keywords]}
                      onSelect={() => goSurface(s)}
                    >
                      {s === "papelera" ? (
                        <Trash2
                          className="mr-1 inline h-3.5 w-3.5 align-[-2px]"
                          strokeWidth={2.5}
                          aria-hidden="true"
                        />
                      ) : s === "espacio" ? (
                        <Asterisk
                          className="mr-1 inline h-3.5 w-3.5 align-[-2px]"
                          strokeWidth={2.5}
                          aria-hidden="true"
                        />
                      ) : s === "ajustes" ? (
                        <Settings
                          className="mr-1 inline h-3.5 w-3.5 align-[-2px]"
                          strokeWidth={2.5}
                          aria-hidden="true"
                        />
                      ) : null}{" "}
                      <span className="vcmd-row">
                        {SURFACE_META[s].label}
                        {s === "iql" && <span className="vcmd-phase">Fase 2</span>}
                      </span>
                    </PaletteItem>
                  ))}
                </Command.Group>
              ))}
              {pinnedVisible && (
                <Command.Group heading={tt(lang, "palette.systemGroup", "Sistema")}>
                  <PaletteItem
                    value={`nav:${PINNED_SURFACE}`}
                    keywords={[
                      PINNED_SURFACE,
                      SURFACE_META[PINNED_SURFACE].label.toLowerCase(),
                      ...SURFACE_META[PINNED_SURFACE].keywords,
                    ]}
                    onSelect={() => goSurface(PINNED_SURFACE)}
                  >
                    <Settings
                      className="mr-1 inline h-3.5 w-3.5 align-[-2px]"
                      strokeWidth={2.5}
                      aria-hidden="true"
                    />{" "}
                    <span className="vcmd-row">{SURFACE_META[PINNED_SURFACE].label}</span>
                  </PaletteItem>
                </Command.Group>
              )}

              {/* VS-17: favoritos persistidos (ns o ns/key). key → Inspector;
                  namespace → MEMORIAS (mismo comportamiento que el sidebar). */}
              <Command.Group heading={tt(lang, "palette.favGroup", "Favoritos")}>
                {favorites.length === 0 ? (
                  <Command.Item value="fav-vacio" disabled>
                    {tt(lang, "palette.favEmpty", "sin favoritos — usá ★")}
                  </Command.Item>
                ) : (
                  favorites.map((f) => (
                    <PaletteItem
                      key={`${f.namespace}:${f.key ?? ""}`}
                      value={`fav:${f.namespace}:${f.key ?? ""}`}
                      keywords={["favorito", "favorite", "star", f.namespace, f.key ?? ""]}
                      onSelect={() => {
                        setRecents(
                          pushPaletteRecent({
                            kind: "record",
                            ns: f.namespace,
                            key: f.key ?? "",
                            label: f.key ? `${f.namespace}/${f.key}` : f.namespace,
                          }),
                        );
                        onOpenFavorite(f);
                        onOpenChange(false);
                      }}
                    >
                      <span className="vcmd-row">
                        ★ {f.key ? `${f.namespace}/${f.key}` : f.namespace}
                      </span>
                    </PaletteItem>
                  ))
                )}
              </Command.Group>

              <Command.Group heading={tt(lang, "palette.nsGroup", "Abrir namespace (en MEMORIAS)")}>
                {namespaces.length === 0 ? (
                  <Command.Item value="ns-vacio" disabled>
                    {tt(lang, "palette.nsEmpty", "sin registros")}
                  </Command.Item>
                ) : (
                  namespaces.map((n) => (
                    <PaletteItem
                      key={n.name}
                      value={`ns:${n.name}`}
                      keywords={["namespace", n.name]}
                      onSelect={() => goSurface("memorias")}
                    >
                      <span className="vcmd-row">◆ {n.name}</span>
                      <span className="vcmd-count">{n.count}</span>
                    </PaletteItem>
                  ))
                )}
              </Command.Group>

              <Command.Group heading={tt(lang, "palette.actionsGroup", "Acciones")}>
                <PaletteItem
                  value="accion-buscar"
                  kbd="Alt+B"
                  keywords={["buscar", "key", "search", "query"]}
                  onSelect={() => runAction("buscar", "Buscar key…")}
                >
                  <Search
                    className="mr-1 inline h-3.5 w-3.5 align-[-2px]"
                    strokeWidth={2.5}
                    aria-hidden="true"
                  />{" "}
                  <span className="vcmd-row">{tt(lang, "palette.searchAction", "Buscar key…")}</span>
                </PaletteItem>
                <PaletteItem
                  value="accion-exportar"
                  kbd="Alt+E"
                  keywords={["exportar", "export", "jsonl", "snapshot"]}
                  onSelect={() => runAction("exportar", "Exportar memorias (.jsonl)")}
                >
                  <ArrowDownToLine
                    className="mr-1 inline h-3.5 w-3.5 align-[-2px]"
                    strokeWidth={2.5}
                    aria-hidden="true"
                  />{" "}
                  <span className="vcmd-row">{tt(lang, "palette.exportAction", "Exportar memorias (.jsonl)")}</span>
                </PaletteItem>
                <PaletteItem
                  value="accion-borrar"
                  kbd="Alt+D"
                  keywords={["borrar", "delete", "eliminar", "papelera", "trash"]}
                  onSelect={() => runAction("borrar", "Borrar registro…")}
                >
                  <span className="vcmd-row">{tt(lang, "palette.deleteAction", "✕ Borrar registro…")}</span>
                </PaletteItem>
                <PaletteItem
                  value="accion-undo"
                  kbd="Ctrl+Z"
                  keywords={["deshacer", "undo", "revert"]}
                  onSelect={() => runAction("undo", "Deshacer")}
                >
                  <span className="vcmd-row">{tt(lang, "palette.undoAction", "↺ Deshacer")}</span>
                </PaletteItem>
                <PaletteItem
                  value="accion-tema"
                  kbd="Alt+T"
                  keywords={["tema", "theme", "dark", "light", "oscuro", "claro"]}
                  onSelect={() => runAction("tema", "Tema claro/oscuro")}
                >
                  {dark ? (
                    <>
                      <Sun
                        className="mr-1 inline h-3.5 w-3.5 align-[-2px]"
                        strokeWidth={2.5}
                        aria-hidden="true"
                      />{" "}
                      <span className="vcmd-row">{tt(lang, "palette.themeLight", "Tema claro")}</span>
                    </>
                  ) : (
                    <>
                      <Moon
                        className="mr-1 inline h-3.5 w-3.5 align-[-2px]"
                        strokeWidth={2.5}
                        aria-hidden="true"
                      />{" "}
                      <span className="vcmd-row">{tt(lang, "palette.themeDark", "Tema oscuro")}</span>
                    </>
                  )}
                </PaletteItem>
              </Command.Group>

              {/* VS-17: últimas N búsquedas, re-ejecutables (onSearch). */}
              <Command.Group heading={tt(lang, "palette.histGroup", "Historial de búsqueda")}>
                {history.length === 0 ? (
                  <Command.Item value="hist-vacio" disabled>
                    {tt(lang, "palette.histEmpty", "sin búsquedas recientes")}
                  </Command.Item>
                ) : (
                  history.map((h) => (
                    <PaletteItem
                      key={h}
                      value={`hist:${h}`}
                      keywords={["historial", "history", "reciente", "recent", h]}
                      onSelect={() => {
                        onSearch(h);
                        onOpenChange(false);
                      }}
                    >
                      <span className="vcmd-row">↺ {h}</span>
                    </PaletteItem>
                  ))
                )}
                {history.length > 0 && (
                  <PaletteItem
                    value="hist-limpiar"
                    keywords={["historial", "history", "limpiar", "clear"]}
                    onSelect={() => {
                      onClearHistory();
                      onOpenChange(false);
                    }}
                  >
                    {tt(lang, "palette.clearHist", "✕ Limpiar historial")}
                  </PaletteItem>
                )}
              </Command.Group>
            </>
          )}
        </Command.List>

        <div className="vcmd-footer">
          {activeConnection ? (
            <span>
              {tp(lang, "palette.footerActive", "◆ namespace activo · {c}", { c: activeConnection })}{" "}
            </span>
          ) : null}
          <span>{tt(lang, "palette.footerHint", "? atajos · ↑↓ mover · Enter abrir · Esc cerrar")}</span>
        </div>
      </Command.Dialog>

      {/* Evolución A: el dialog usa panel-flat + shadow-overlay (clases); acá
          solo internos cmdk — sin border-4, sin sombras globales, overlines
          label-tech (Space Mono 11px uppercase), datos en sans, sin Anton. */}
      <style>{`
        [cmdk-overlay] { background: rgba(0, 0, 0, 0.55); }
        [cmdk-dialog].vcmd-dialog {
          position: fixed;
          top: 16vh;
          left: 50%;
          z-index: 60;
          transform: translateX(-50%);
          width: min(620px, 92vw);
          color: var(--color-foreground);
          font-family: var(--font-geist-sans);
        }
        [cmdk-input] {
          width: 100%;
          border: 0;
          border-bottom: 1px solid var(--border-separator);
          background: transparent;
          padding: 12px 14px;
          font-size: 15px;
          color: var(--color-foreground);
          outline: none;
        }
        [cmdk-input]::placeholder { color: var(--color-muted-foreground); }
        [cmdk-list] {
          max-height: 52vh;
          overflow-y: auto;
          scroll-padding-block: 6px;
        }
        [cmdk-list-sizer] { padding: 8px; }
        [cmdk-group-heading] {
          padding: 10px 10px 4px;
          font-family: var(--font-space-mono);
          font-size: 11px;
          text-transform: uppercase;
          letter-spacing: 0.1em;
          color: var(--color-muted-foreground);
        }
        [cmdk-item] {
          display: flex;
          align-items: center;
          gap: 10px;
          padding: 8px 10px;
          font-size: 13px;
          cursor: pointer;
          border-radius: 2px;
        }
        [cmdk-item][data-selected="true"] {
          background: var(--color-neon);
          color: var(--color-background);
        }
        [cmdk-item][aria-disabled="true"] { opacity: 0.5; cursor: default; }
        [cmdk-item] kbd {
          border: 1px solid var(--border-separator);
          background: var(--color-background);
          padding: 1px 6px;
          font-family: var(--font-space-mono);
          font-size: 10px;
          text-transform: uppercase;
          color: var(--color-foreground);
          white-space: nowrap;
        }
        [cmdk-item][data-selected="true"] kbd {
          border-color: var(--color-background);
          background: transparent;
          color: var(--color-background);
        }
        [cmdk-empty] {
          padding: 12px 10px;
          font-family: var(--font-space-mono);
          font-size: 11px;
          text-transform: uppercase;
          letter-spacing: 0.1em;
          color: var(--color-muted-foreground);
        }
        .vcmd-phase {
          margin-left: 4px;
          font-family: var(--font-space-mono);
          font-size: 9px;
          text-transform: uppercase;
          color: var(--color-muted-foreground);
        }
        [cmdk-item][data-selected="true"] .vcmd-phase { color: inherit; }
        .vcmd-row { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
        .vcmd-sub {
          display: block;
          font-size: 11px;
          opacity: 0.75;
          overflow: hidden;
          text-overflow: ellipsis;
          white-space: nowrap;
        }
        .vcmd-count {
          margin-left: auto;
          font-family: var(--font-space-mono);
          font-size: 11px;
          color: var(--color-muted-foreground);
        }
        [cmdk-item][data-selected="true"] .vcmd-count { color: inherit; }
        .vcmd-footer {
          display: flex;
          justify-content: space-between;
          gap: 8px;
          border-top: 1px solid var(--border-separator);
          padding: 6px 12px;
          font-family: var(--font-space-mono);
          font-size: 11px;
          text-transform: uppercase;
          letter-spacing: 0.1em;
          color: var(--color-muted-foreground);
        }
      `}</style>
    </>
  );
}
