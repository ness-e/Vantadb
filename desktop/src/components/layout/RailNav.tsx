// RailNav (P3-5): the 7-destination rail, config-driven.
//
// Same buttons as the legacy flat list (identical labels, titles, icons,
// roles — e2e selectors unchanged), grouped per NAV_GROUPS so the IA reads
// as destinations, not features. Single-surface groups render the button
// directly (no toggle chrome for one child); multi-surface groups get a
// header toggle (aria-expanded) that defaults open. AJUSTES stays pinned
// below the groups (same component, separated visually).
import { useState, type ReactNode } from "react";
import { Asterisk, Settings as SettingsIcon, Trash2 } from "lucide-react";
import { tt, type DesktopLang } from "../../i18n";
import { NAV_GROUPS, PINNED_SURFACE, groupSurfaces, type NavGroup } from "../../app/navigation";
import type { Surface } from "../../app/routes";
import { NavButton } from "../../shared/ui/primitives";

function surfaceButton(
  s: Surface,
  surface: Surface,
  lang: DesktopLang,
  onNavigate: (s: Surface) => void,
): ReactNode {
  const active = surface === s;
  const go = () => onNavigate(s);
  switch (s) {
    case "resumen":
      return (
        <NavButton
          key={s}
          icon="◫"
          label="RESUMEN"
          title={tt(lang, "shell.goResumen", "Ir a RESUMEN — vista general de operaciones")}
          active={active}
          onClick={go}
        />
      );
    case "memorias":
      return (
        <NavButton
          key={s}
          icon="▦"
          label="MEMORIAS"
          title={tt(lang, "shell.goMemorias", "Ir a MEMORIAS — ingestar y explorar registros")}
          active={active}
          onClick={go}
        />
      );
    case "papelera":
      return (
        <NavButton
          key={s}
          icon={<Trash2 className="h-4 w-4" strokeWidth={1.75} />}
          label="PAPELERA"
          hint="Ctrl+Z"
          title={tt(
            lang,
            "shell.goPapelera",
            "Ir a PAPELERA — registros borrados (restaurar o purgar)",
          )}
          active={active}
          onClick={go}
        />
      );
    case "actividad":
      return (
        <NavButton
          key={s}
          icon="◷"
          label="ACTIVIDAD"
          title={tt(lang, "shell.goActividad", "Ir a ACTIVIDAD — audit log de la base")}
          active={active}
          onClick={go}
        />
      );
    case "retrieval":
      return (
        <NavButton
          key={s}
          icon="⛁"
          label="BÚSQUEDA"
          title={tt(
            lang,
            "shell.goBusqueda",
            "Ir a BÚSQUEDA — lente retrieval híbrida (BM25 + vector)",
          )}
          active={active}
          onClick={go}
        />
      );
    case "indices":
      return (
        <NavButton
          key={s}
          icon="⠿"
          label="ÍNDICES"
          title={tt(lang, "shell.goIndices", "Ir a ÍNDICES — estado de HNSW, BM25 y WAL")}
          active={active}
          onClick={go}
        />
      );
    case "consolidar":
      return (
        <NavButton
          key={s}
          icon="⇄"
          label="CONSOLIDAR"
          title={tt(
            lang,
            "shell.goConsolidar",
            "Ir a CONSOLIDAR — detectar y fusionar duplicados",
          )}
          active={active}
          onClick={go}
        />
      );
    case "iql":
      return (
        <NavButton
          key={s}
          icon="⌘"
          label="IQL"
          title={tt(lang, "shell.goIql", "Ir a IQL — consola de queries sobre grafo")}
          active={active}
          onClick={go}
        />
      );
    case "espacio":
      return (
        <NavButton
          key={s}
          icon={<Asterisk className="h-4 w-4" strokeWidth={1.75} />}
          label="ESPACIO"
          title={tt(lang, "shell.goEspacio", "Ir a ESPACIO — proyección 2D de embeddings")}
          active={active}
          onClick={go}
        />
      );
    case "memoria":
      return (
        <NavButton
          key={s}
          icon="◉"
          label="MEMORIA"
          title={tt(
            lang,
            "shell.goMemoria",
            "Ir a MEMORIA — escenas con heat, persona, skills versionadas y generation log (L1/L2/L3)",
          )}
          active={active}
          onClick={go}
        />
      );
    case "proxy":
      return (
        <NavButton
          key={s}
          icon="⇋"
          label="PROXY"
          title={tt(
            lang,
            "shell.goProxy",
            "Ir a PROXY — TurnReports, sesiones activas, cola write-back y rate-limit del proxy local",
          )}
          active={active}
          onClick={go}
        />
      );
    case "ajustes":
      return (
        <NavButton
          key={s}
          icon={<SettingsIcon className="h-4 w-4" strokeWidth={1.75} />}
          label="AJUSTES"
          title={tt(
            lang,
            "shell.goAjustes",
            "Ir a AJUSTES — perfiles de conexión (server + Bearer), defaults de búsqueda e idioma",
          )}
          active={active}
          onClick={go}
        />
      );
  }
}

function GroupBlock({
  group,
  lang,
  surface,
  onNavigate,
}: {
  group: NavGroup;
  lang: DesktopLang;
  surface: Surface;
  onNavigate: (s: Surface) => void;
}) {
  const [open, setOpen] = useState(true);
  const members = groupSurfaces(group);
  const isActive = members.includes(surface);
  if (group.secondaries.length === 0) {
    return <>{surfaceButton(group.primary, surface, lang, onNavigate)}</>;
  }
  return (
    <div>
      <button
        type="button"
        aria-expanded={open}
        aria-label={tt(lang, group.labelKey, group.fallback)}
        title={tt(lang, group.labelKey, group.fallback)}
        onClick={() => setOpen((v) => !v)}
        className={`flex w-full items-center gap-2 border-b-2 border-foreground px-3 py-1 text-left label-tech ${
          isActive ? "text-accent-text" : "text-muted-foreground"
        }`}
      >
        <span aria-hidden="true">{open ? "▾" : "▸"}</span>
        {tt(lang, group.labelKey, group.fallback)}
      </button>
      {open && (
        <div className="mt-2 space-y-2">
          {members.map((s) => surfaceButton(s, surface, lang, onNavigate))}
        </div>
      )}
    </div>
  );
}

export function RailNav({
  surface,
  lang,
  onNavigate,
}: {
  surface: Surface;
  lang: DesktopLang;
  onNavigate: (s: Surface) => void;
}) {
  return (
    <div className="space-y-3">
      {NAV_GROUPS.map((g) => (
        <GroupBlock key={g.id} group={g} lang={lang} surface={surface} onNavigate={onNavigate} />
      ))}
      <div className="border-t-2 border-foreground pt-3">
        {surfaceButton(PINNED_SURFACE, surface, lang, onNavigate)}
      </div>
    </div>
  );
}
