// DESKTOP-31 + P3-9: superficie AJUSTES — 11 secciones (nav lateral +
// contenido). Contenido real donde hay backing (perfiles con keychain,
// defaults, idioma, tema, embeddings, storage export/import/reset, jobs en
// vivo, privacidad, atajos verificados, acerca de); placeholders honestos
// (comingSoon) donde el backing llega después (Editor, Actualizaciones).
//
// Persistencia vía connectionPrefs (localStorage inyectable, patrón DESKTOP-23);
// la conexión real pasa por actions.connectNativePath/connectServerCfg del hook
// useConnectionState — sin comandos Tauri nuevos (el transporte Bearer ya vive
// en Rust: ServerClientConfig.token).
// DESKTOP-40 (slice 1): strings vía tt()/tp() (desktop/src/i18n, catálogo
// propio ES/EN mínimo); idioma fuente = connectionPrefs.lang.
import { FormEvent, useEffect, useRef, useState } from "react";
import { connectionPrefs, ConnectionProfile, profileTarget } from "../store/connections";
import { EMBED_MODELS, EmbedModelId, embedPrefs } from "../store/embed-prefs";
import { tp, tt, type DesktopLang } from "../i18n";
import {
  secretDelete,
  secretGet,
  secretSet,
  stripTokens,
  supportsKeychain,
  tokenAliasFor,
} from "../lib/secrets";
import { appTheme, type ThemePreference } from "../lib/theme";
import {
  applyConfigSnapshot,
  parseConfigFile,
  resetAllSettings,
  serializeConfig,
  snapshotConfig,
} from "../lib/appConfig";
import { saveTextFile } from "../lib/nativeFiles";
import { useJobsPoll } from "../lib/jobs-poll";
import { isEmbedded, isWasm } from "../transport";
import { APP_NAME, APP_VERSION } from "../lib/appInfo";
import { CopyButton } from "../components/copy/CopyButton";
import { Button } from "../shared/ui/Button";
import { CapabilityNote } from "../components/layout/CapabilityGate";

interface Props {
  /** WEB-05: en build embebido no hay multi-conexión → ocultar perfiles. */
  embedded?: boolean;
  busy?: boolean;
  onConnectNative: (path: string) => Promise<string | null>;
  onConnectServer: (url: string, port: number, token: string) => Promise<string | null>;
  onNotice: (msg: string) => void;
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="panel-flat p-5">
      <h2 className="label-tech m-0 text-neon">{title}</h2>
      <div className="mt-3">{children}</div>
    </section>
  );
}

const inputCls = "w-full border border-control bg-surface-inset px-2.5 py-1.5 text-sm";

type SettingsSection =
  | "appearance"
  | "connections"
  | "search"
  | "embeddings"
  | "storage"
  | "jobs"
  | "privacy"
  | "updates"
  | "keyboard"
  | "about"
  | "editor";

const SECTION_ORDER: SettingsSection[] = [
  "appearance",
  "connections",
  "search",
  "embeddings",
  "storage",
  "jobs",
  "privacy",
  "updates",
  "keyboard",
  "about",
  "editor",
];

function sectionTitle(lang: DesktopLang, s: SettingsSection): string {
  switch (s) {
    case "appearance":
      return tt(lang, "settings.secAppearance", "Apariencia");
    case "connections":
      return tt(lang, "settings.secConnections", "Conexiones");
    case "search":
      return tt(lang, "settings.searchDefaults", "Defaults de búsqueda");
    case "embeddings":
      return tt(lang, "settings.secEmbeddings", "Embeddings");
    case "storage":
      return tt(lang, "settings.secStorage", "Almacenamiento");
    case "jobs":
      return tt(lang, "settings.secJobs", "Trabajos");
    case "privacy":
      return tt(lang, "settings.secPrivacy", "Privacidad");
    case "updates":
      return tt(lang, "settings.secUpdates", "Actualizaciones");
    case "keyboard":
      return tt(lang, "settings.secKeyboard", "Atajos");
    case "about":
      return tt(lang, "settings.secAbout", "Acerca de");
    case "editor":
      return tt(lang, "settings.secEditor", "Editor");
  }
}

export default function Settings({
  embedded = false,
  busy = false,
  onConnectNative,
  onConnectServer,
  onNotice,
}: Props) {
  // Estado local hidratado del store una vez al montar; cada mutación es
  // write-through (el store persiste y este estado espeja para el render).
  const [prefs, setPrefs] = useState(connectionPrefs.get());
  const sync = () => setPrefs(connectionPrefs.get());
  const lang: DesktopLang = prefs.lang ?? "es";
  const [section, setSection] = useState<SettingsSection>("connections");

  // Formulario de nuevo perfil.
  const [name, setName] = useState("");
  const [kind, setKind] = useState<ConnectionProfile["kind"]>("server");
  const [path, setPath] = useState("vantadb-local");
  const [url, setUrl] = useState("http://127.0.0.1");
  const [port, setPort] = useState(8080);
  const [token, setToken] = useState("");

  // P3-9 Apariencia: preferencia de tema (el singleton la aplica; este espejo
  // solo re-renderiza el botón — la fuente es appTheme()).
  const [themePref, setThemePref] = useState<ThemePreference>(() => appTheme().pref);
  useEffect(() => {
    setThemePref(appTheme().pref);
  }, [section]);

  // Storage: import file + reset confirm (locales a la sección).
  const fileRef = useRef<HTMLInputElement>(null);
  const [confirmReset, setConfirmReset] = useState(false);
  const [needsReload, setNeedsReload] = useState(false);
  const jobs = useJobsPoll();

  // One-shot per session: moves any Bearer token found in
  // localStorage["vanta.connections.v1"] profiles into the OS keychain and
  // rewrites the prefs without tokens (Batch B4).
  // (Migration effect — unchanged.)
  useEffect(() => {
    if (keychainMigrationDone || !supportsKeychain()) {
      keychainMigrationDone = true;
      return;
    }
    keychainMigrationDone = true;
    void (async () => {
      try {
        const raw = localStorage.getItem("vanta.connections.v1");
        if (!raw) return;
        const { prefs: stripped, moved } = stripTokens(JSON.parse(raw));
        if (moved.length === 0) return;
        const saved = new Set<string>();
        for (const m of moved) {
          try {
            await secretSet(m.alias, m.token);
            saved.add(m.alias);
          } catch {
            // Keychain write failed — re-attach that token below.
          }
        }
        // Keep tokens whose keychain write failed in the profile object so
        // connecting still works; successes stay keychain-only.
        const profiles = stripped.profiles?.map((p) => {
          const alias = tokenAliasFor(p.id);
          if (saved.has(alias)) return p;
          const orig = moved.find((m) => m.alias === alias);
          return orig ? { ...p, token: orig.token } : p;
        });
        connectionPrefs.set({ ...stripped, profiles });
        sync();
      } catch {
        // Corrupt storage → sanitize-on-read already handles it; skip.
      }
    })();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function handleAddProfile(e: FormEvent) {
    e.preventDefault();
    if (!name.trim()) return;
    // B4: Bearer tokens go to the OS keychain, never into the profile object
    // (web build keeps the legacy in-profile token — no keychain there).
    const id = crypto.randomUUID();
    let inlineToken: string | undefined = token || undefined;
    if (token && supportsKeychain()) {
      try {
        await secretSet(tokenAliasFor(id), token);
        inlineToken = undefined;
      } catch {
        // Keychain unavailable → keep the token inline so connect works.
      }
    }
    connectionPrefs.upsertProfile(
      kind === "native"
        ? { id, name: name.trim(), kind, path }
        : { id, name: name.trim(), kind, url, port, token: inlineToken },
    );
    setName("");
    setToken("");
    sync();
    onNotice(tp(lang, "settings.profileSaved", 'Perfil "{name}" guardado.', { name: name.trim() }));
  }

  async function connectProfile(p: ConnectionProfile) {
    // B4: resolve the Bearer from the keychain when the profile stores none.
    let inlineToken = p.token ?? "";
    if (!inlineToken && p.kind === "server" && supportsKeychain()) {
      try {
        inlineToken = (await secretGet(tokenAliasFor(p.id))) ?? "";
      } catch {
        inlineToken = "";
      }
    }
    const id =
      p.kind === "native"
        ? await onConnectNative(p.path ?? "")
        : await onConnectServer(p.url ?? "", p.port ?? 8080, inlineToken);
    if (id) {
      connectionPrefs.set({ activeProfileId: p.id });
      sync();
      onNotice(
        tp(lang, "settings.connectedVia", 'Conectado vía perfil "{name}".', { name: p.name }),
      );
    }
  }

  function removeProfile(p: ConnectionProfile) {
    connectionPrefs.removeProfile(p.id);
    // B4: best-effort keychain cleanup (missing entry = success server-side).
    if (supportsKeychain()) void secretDelete(tokenAliasFor(p.id)).catch(() => {});
    sync();
    onNotice(tp(lang, "settings.profileRemoved", 'Perfil "{name}" eliminado.', { name: p.name }));
  }

  async function handleExportSettings() {
    const text = serializeConfig(snapshotConfig());
    const res = await saveTextFile("vanta-settings.json", text);
    if (res.saved) {
      onNotice(
        tt(lang, "settings.exported", "Ajustes exportados (sin tokens: el keychain no viaja)."),
      );
    }
  }

  async function handleImportFile(file: File) {
    try {
      const parsed = parseConfigFile(await file.text());
      if (!parsed.ok) {
        onNotice(tt(lang, "settings.importBadFile", "Archivo inválido: no es un JSON de ajustes."));
        return;
      }
      const report = applyConfigSnapshot(parsed.snapshot);
      sync();
      setNeedsReload(true);
      onNotice(
        tp(
          lang,
          "settings.imported",
          "Ajustes importados ({n} secciones) — recargá para aplicar.",
          { n: String(report.applied.length) },
        ),
      );
    } catch {
      onNotice(tt(lang, "settings.importBadFile", "Archivo inválido: no es un JSON de ajustes."));
    }
  }

  function systemInfo(): string {
    return [
      `${APP_NAME} v${APP_VERSION}`,
      `transport: ${isWasm ? "wasm" : isEmbedded ? "web" : "tauri"}`,
      `lang: ${lang}`,
      `theme: ${appTheme().pref}`,
    ].join("\n");
  }

  const profiles = prefs.profiles ?? [];
  const transportLabel = isWasm ? "wasm" : isEmbedded ? "web" : "tauri";

  return (
    <div className="mx-auto flex max-w-5xl flex-col gap-4 p-6 md:flex-row">
      {/* Nav de secciones */}
      <nav
        aria-label={tt(lang, "settings.navAria", "Secciones de ajustes")}
        className="flex shrink-0 flex-row gap-1 overflow-x-auto md:w-48 md:flex-col"
      >
        {SECTION_ORDER.map((s) => (
          <button
            key={s}
            type="button"
            aria-current={section === s ? "page" : undefined}
            onClick={() => setSection(s)}
            className={`press whitespace-nowrap border-2 border-foreground px-3 py-1.5 text-left text-xs font-semibold ${
              section === s ? "bg-foreground text-background" : "bg-background"
            }`}
          >
            {sectionTitle(lang, s)}
          </button>
        ))}
      </nav>

      <div className="min-w-0 flex-1">
        {section === "appearance" && (
          <Section title={sectionTitle(lang, "appearance")}>
            <div className="space-y-4">
              <div>
                <div className="label-tech text-muted-foreground">
                  {tt(lang, "settings.theme", "Tema")}
                </div>
                <div className="mt-1 flex items-center gap-2">
                  <Button
                    size="sm"
                    onClick={() => {
                      appTheme().cycle();
                      setThemePref(appTheme().pref);
                    }}
                  >
                    {tp(lang, "settings.themeCurrent", "Actual: {t}", {
                      t: tp(lang, `shell.theme_${themePref}`, themePref, {}),
                    })}
                  </Button>
                  <span className="font-tech text-xs text-muted-foreground">
                    {tt(
                      lang,
                      "settings.themeHint",
                      "Claro → oscuro → sistema (sigue al SO en vivo).",
                    )}
                  </span>
                </div>
              </div>
              <div>
                <div className="label-tech text-muted-foreground">
                  {tt(lang, "settings.language", "Idioma")}
                </div>
                <div className="mt-1 flex gap-2">
                  {(["es", "en"] as const).map((l) => (
                    <button
                      key={l}
                      type="button"
                      onClick={() => {
                        connectionPrefs.set({ lang: l });
                        sync();
                      }}
                      aria-pressed={prefs.lang === l}
                      className={`press border-2 border-foreground px-4 py-1.5 text-sm font-bold ${
                        prefs.lang === l ? "bg-neon text-accent-foreground" : "bg-background"
                      }`}
                    >
                      {l === "es" ? "ESPAÑOL" : "ENGLISH"}
                    </button>
                  ))}
                </div>
              </div>
            </div>
          </Section>
        )}

        {section === "connections" && (
          <Section title={sectionTitle(lang, "connections")}>
            {!embedded ? (
              <>
                {profiles.length === 0 ? (
                  <p className="font-tech text-[11px] text-muted-foreground">
                    {tt(
                      lang,
                      "settings.noProfiles",
                      "Sin perfiles — guardá uno abajo para reconectar con un clic.",
                    )}
                  </p>
                ) : (
                  <ul className="m-0 list-none space-y-1 p-0">
                    {profiles.map((p) => {
                      const active = prefs.activeProfileId === p.id;
                      return (
                        <li
                          key={p.id}
                          className={`flex items-center gap-2 border-t-2 border-foreground py-2 ${
                            active ? "bg-neon/10" : ""
                          }`}
                        >
                          <span
                            className={`inline-block h-2 w-2 shrink-0 rounded-full border border-foreground ${
                              active ? "bg-neon" : "bg-paper"
                            }`}
                          />
                          <button
                            type="button"
                            onClick={() => void connectProfile(p)}
                            className="cursor-pointer border-none bg-transparent text-left"
                            disabled={busy}
                          >
                            <span className="font-semibold">{p.name}</span>
                            <span className="ml-2 label-tech text-muted-foreground">
                              {p.kind}
                            </span>
                            <span className="ml-2 truncate font-tech text-xs text-muted-foreground">
                              {profileTarget(p)}
                            </span>
                          </button>
                          <button
                            type="button"
                            onClick={() => void connectProfile(p)}
                            disabled={busy}
                            className="press ml-auto shrink-0 border-2 border-foreground bg-background px-2 py-0.5 text-xs font-semibold disabled:opacity-50"
                          >
                            {tt(lang, "settings.connect", "conectar")}
                          </button>
                          <button
                            type="button"
                            onClick={() => removeProfile(p)}
                            aria-label={tp(lang, "settings.removeProfile", "Eliminar {name}", {
                              name: p.name,
                            })}
                            className="press flex h-7 w-7 shrink-0 items-center justify-center border-2 border-foreground bg-background text-xs"
                          >
                            ✕
                          </button>
                        </li>
                      );
                    })}
                  </ul>
                )}

                <form
                  onSubmit={handleAddProfile}
                  className="mt-4 space-y-2 border-t-2 border-dashed border-muted-foreground pt-4"
                >
                  <div className="flex gap-2">
                    <input
                      value={name}
                      onChange={(e) => setName(e.target.value)}
                      placeholder={tt(lang, "settings.profileName", "Nombre del perfil")}
                      aria-label={tt(lang, "settings.profileName", "Nombre del perfil")}
                      className={inputCls}
                    />
                    <select
                      value={kind}
                      onChange={(e) => setKind(e.target.value as ConnectionProfile["kind"])}
                      aria-label={tt(lang, "settings.connType", "Tipo de conexión")}
                      className={inputCls}
                    >
                      <option value="server">{tt(lang, "settings.server", "Server remoto")}</option>
                      <option value="native">{tt(lang, "settings.native", "Nativo (path)")}</option>
                    </select>
                  </div>
                  {kind === "native" ? (
                    <input
                      value={path}
                      onChange={(e) => setPath(e.target.value)}
                      placeholder={tt(lang, "settings.nativePath", "Ruta de base de datos")}
                      aria-label={tt(lang, "settings.nativePath", "Ruta nativa")}
                      className={inputCls}
                    />
                  ) : (
                    <>
                      <div className="flex gap-2">
                        <input
                          value={url}
                          onChange={(e) => setUrl(e.target.value)}
                          placeholder="http://host"
                          aria-label={tt(lang, "settings.serverUrl", "URL del servidor")}
                          className={`${inputCls} min-w-0 flex-1`}
                        />
                        <input
                          type="number"
                          value={port}
                          onChange={(e) => setPort(Number(e.target.value) || 0)}
                          placeholder={tt(lang, "settings.port", "Puerto")}
                          aria-label={tt(lang, "settings.port", "Puerto")}
                          className={`${inputCls} w-24`}
                        />
                      </div>
                      <input
                        type="password"
                        value={token}
                        onChange={(e) => setToken(e.target.value)}
                        placeholder={tt(lang, "settings.bearer", "Bearer token (opcional)")}
                        aria-label={tt(lang, "settings.bearer", "Bearer token")}
                        autoComplete="off"
                        className={inputCls}
                      />
                    </>
                  )}
                  <button
                    type="submit"
                    className="press border-2 border-foreground bg-neon px-3 py-1.5 text-xs font-bold text-accent-foreground"
                  >
                    {tt(lang, "settings.saveProfile", "+ GUARDAR PERFIL")}
                  </button>
                </form>
              </>
            ) : (
              <p className="font-tech text-[11px] text-muted-foreground">
                {tt(
                  lang,
                  "settings.embeddedNote",
                  "Build embebido: una sola conexión implícita al servidor que sirve la consola.",
                )}
              </p>
            )}
          </Section>
        )}

        {section === "search" && (
          <Section title={sectionTitle(lang, "search")}>
            <div className="flex flex-wrap items-end gap-3">
              <label className="flex flex-col gap-1">
                <span className="label-tech text-muted-foreground">
                  top_k
                </span>
                <input
                  type="number"
                  min={1}
                  value={prefs.topK ?? 8}
                  onChange={(e) => {
                    const topK = Math.max(1, Number(e.target.value) || 8);
                    connectionPrefs.set({ topK });
                    sync();
                  }}
                  className={`${inputCls} w-24`}
                />
              </label>
              <label className="flex flex-col gap-1">
                <span className="label-tech text-muted-foreground">
                  {tt(lang, "settings.mode", "modo")}
                </span>
                <select
                  value={prefs.mode ?? "hybrid"}
                  onChange={(e) => {
                    connectionPrefs.set({ mode: e.target.value as "hybrid" | "vector" });
                    sync();
                  }}
                  className={inputCls}
                >
                  <option value="hybrid">
                    {tt(lang, "settings.modeHybrid", "Híbrido (BM25 · HNSW · RRF)")}
                  </option>
                  <option value="vector">{tt(lang, "settings.modeVector", "Vectorial")}</option>
                </select>
              </label>
            </div>
            <p className="mt-2 font-tech text-xs text-muted-foreground">
              {tt(
                lang,
                "settings.searchHint",
                "La búsqueda global del topbar usa estos defaults cuando no hay filtros activos.",
              )}
            </p>
          </Section>
        )}

        {section === "embeddings" && (
          <Section title={tt(lang, "settings.embedTitle", "Modelo de embedding (local)")}>
            <div className="flex flex-col gap-2">
              <label className="flex flex-col gap-1">
                <span className="label-tech text-muted-foreground">
                  {tt(lang, "settings.embedModel", "modelo")}
                </span>
                <select
                  value={embedPrefs.get().model}
                  onChange={(e) => {
                    embedPrefs.set({ model: e.target.value as EmbedModelId });
                    sync();
                  }}
                  aria-label={tt(lang, "settings.embedTitle", "Modelo de embedding (local)")}
                  className={inputCls}
                >
                  {EMBED_MODELS.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                </select>
              </label>
              <p className="font-tech text-xs text-muted-foreground">
                {tt(
                  lang,
                  "settings.embedHint",
                  "Modelo ONNX usado por vanta_embed_text. El default (multilingual-e5-small) coincide con embeddings/manifest.json. Cambialo solo si el modelo esta descargado via python embeddings/download.py --only <id>. Si el backend no expone embed-local, la seleccion se ignora (vector dummy).",
                )}
              </p>
            </div>
          </Section>
        )}

        {section === "storage" && (
          <Section title={sectionTitle(lang, "storage")}>
            <p className="font-tech text-[11px] text-muted-foreground">
              {tt(
                lang,
                "settings.storageHint",
                "Exportá tus ajustes a un archivo, importalos en otra máquina, o volvé a cero. Los Bearer tokens viven en el keychain del SO y nunca viajan en el archivo.",
              )}
            </p>
            <div className="mt-3 flex flex-wrap gap-2">
              <Button size="sm" onClick={() => void handleExportSettings()}>
                {tt(lang, "settings.exportBtn", "Exportar ajustes")}
              </Button>
              <Button size="sm" onClick={() => fileRef.current?.click()}>
                {tt(lang, "settings.importBtn", "Importar ajustes")}
              </Button>
              <input
                ref={fileRef}
                type="file"
                accept=".json,application/json"
                className="hidden"
                aria-label={tt(lang, "settings.importAria", "Elegir archivo de ajustes")}
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  e.target.value = "";
                  if (f) void handleImportFile(f);
                }}
              />
              {!confirmReset ? (
                <Button
                  size="sm"
                  variant="danger"
                  onClick={() => setConfirmReset(true)}
                >
                  {tt(lang, "settings.resetBtn", "Restablecer todo")}
                </Button>
              ) : (
                <>
                  <Button
                    size="sm"
                    variant="danger"
                    onClick={() => {
                      resetAllSettings();
                      setConfirmReset(false);
                      setNeedsReload(true);
                      sync();
                      onNotice(
                        tt(lang, "settings.resetDone", "Ajustes borrados — recargá para aplicar."),
                      );
                    }}
                  >
                    {tt(lang, "settings.resetConfirm", "Confirmar borrado")}
                  </Button>
                  <Button size="sm" onClick={() => setConfirmReset(false)}>
                    {tt(lang, "settings.resetAbort", "Cancelar")}
                  </Button>
                </>
              )}
            </div>
            {needsReload && (
              <div className="mt-3 border-2 border-foreground bg-card p-2">
                <p className="font-tech text-[11px] text-muted-foreground">
                  {tt(
                    lang,
                    "settings.reloadHint",
                    "Los stores se hidran al arrancar: recargá para ver los cambios.",
                  )}
                </p>
                <Button size="sm" onClick={() => window.location.reload()}>
                  {tt(lang, "settings.reloadNow", "Recargar ahora")}
                </Button>
              </div>
            )}
          </Section>
        )}

        {section === "jobs" && (
          <Section title={sectionTitle(lang, "jobs")}>
            <p className="font-tech text-[11px] text-muted-foreground">
              {tp(lang, "settings.jobsHint", "Trabajos activos ahora: {n}.", {
                n: String(jobs.active.length),
              })}
            </p>
            {jobs.active.length > 0 ? (
              <ul className="mt-2 space-y-1">
                {jobs.active.map((j) => (
                  <li key={j.id} className="font-tech text-[11px]">
                    {j.kind} — {j.done}/{j.total}
                    {j.phase ? ` · ${j.phase}` : ""}
                  </li>
                ))}
              </ul>
            ) : (
              <p className="mt-2 font-tech text-[11px] text-muted-foreground">
                {tt(lang, "jobchip.empty", "Sin trabajos activos")}
              </p>
            )}
            <p className="mt-2 font-tech text-xs text-muted-foreground">
              {tt(
                lang,
                "settings.jobsHint2",
                "Los trabajos largos (imports, snapshots) muestran progreso y cancelación donde corren; esta sección es solo observabilidad.",
              )}
            </p>
          </Section>
        )}

        {section === "privacy" && (
          <Section title={sectionTitle(lang, "privacy")}>
            <ul className="list-disc space-y-1 pl-5 font-tech text-[11px] text-muted-foreground">
              <li>
                {tt(
                  lang,
                  "settings.privacyNoTelemetry",
                  "Sin telemetría: la app no emite ningún request que no pidas.",
                )}
              </li>
              <li>
                {tt(
                  lang,
                  "settings.privacyKeychain",
                  "Los Bearer tokens viven en el keychain del SO, nunca en archivos exportados.",
                )}
              </li>
              <li>
                {tt(
                  lang,
                  "settings.privacyCrash",
                  "Los reportes de crash quedan en el log local hasta que elijas copiarlos.",
                )}
              </li>
            </ul>
            <div className="mt-3">
              <CopyButton
                label={tt(lang, "settings.copyInfo", "Copiar info del sistema")}
                title={tt(lang, "settings.copyInfoTitle", "Copiar info al portapapeles")}
                getText={systemInfo}
                onError={onNotice}
              />
            </div>
          </Section>
        )}

        {section === "updates" && (
          <Section title={sectionTitle(lang, "updates")}>
            <p className="font-tech text-[11px] text-muted-foreground">
              {tp(lang, "settings.versionLine", "Versión instalada: {v} ({t}).", {
                v: APP_VERSION,
                t: transportLabel,
              })}
            </p>
            <div className="mt-2">
              <CapabilityNote
                title={tt(lang, "settings.updatesSoonTitle", "Canal de actualizaciones")}
                body={tt(
                  lang,
                  "settings.updatesSoonBody",
                  "Canales estable/beta y chequeo automático llegan con el release público (P1-2c).",
                )}
              />
            </div>
          </Section>
        )}

        {section === "keyboard" && (
          <Section title={sectionTitle(lang, "keyboard")}>
            <table className="w-full border-collapse font-tech text-[11px]">
              <tbody>
                {(
                  [
                    ["Ctrl/⌘ + K", "settings.kbPalette", "Paleta de comandos"],
                    ["Ctrl/⌘ + Z", "settings.kbUndo", "Deshacer (papelera)"],
                    ["Alt + T", "settings.kbTheme", "Cambiar tema"],
                    ["Ctrl + ,", "settings.kbSettings", "Abrir ajustes"],
                    ["? / F1 / F2", "settings.kbHelp", "Ayuda"],
                    ["Esc", "settings.kbEsc", "Cerrar capa superior"],
                  ] as const
                ).map(([kbd, key, fallback]) => (
                  <tr key={kbd} className="border-b border-foreground/40">
                    <td className="py-1 pr-3">
                      <kbd className="border border-foreground bg-background px-1.5 py-0.5">
                        {kbd}
                      </kbd>
                    </td>
                    <td className="py-1 text-muted-foreground">{tt(lang, key, fallback)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </Section>
        )}

        {section === "about" && (
          <Section title={sectionTitle(lang, "about")}>
            <p className="font-display text-2xl text-stencil">{APP_NAME}</p>
            <p className="mt-1 font-tech text-[11px] text-muted-foreground">
              {tp(lang, "settings.aboutLine", "Consola de escritorio · v{version} · {transport}.", {
                version: APP_VERSION,
                transport: transportLabel,
              })}
            </p>
            <div className="mt-3">
              <CopyButton
                label={tt(lang, "settings.copyInfo", "Copiar info del sistema")}
                title={tt(lang, "settings.copyInfoTitle", "Copiar info al portapapeles")}
                getText={systemInfo}
                onError={onNotice}
              />
            </div>
          </Section>
        )}

        {section === "editor" && (
          <Section title={sectionTitle(lang, "editor")}>
            <CapabilityNote
              title={tt(lang, "settings.editorSoonTitle", "Editor")}
              body={tt(lang, "settings.comingSoon", "Disponible próximamente")}
            />
          </Section>
        )}
      </div>
    </div>
  );
}

// One-shot per session: moves any Bearer token found in
// localStorage["vanta.connections.v1"] profiles into the OS keychain and
// rewrites the prefs without tokens (Batch B4).
let keychainMigrationDone = false;
