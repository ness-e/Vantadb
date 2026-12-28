// P7-4: pestaña Snapshots — crear/listar/restaurar snapshots del backend activo.
// Autocontenida: solo usa el bridge `vanta.ts` (comandos P2-7 ya existentes).
// Restore = DESTRUCTIVO: exige confirmación tipeada (nombre exacto) y requiere
// `confirm: true` en el backend. Límite FIND-287: el restore repone solo `data/`
// — los DELETES posteriores al snapshot NO revierten; el modal lo dice.
// Evolución A: `panel-flat`, `label-tech`, sin `border-4`, `shadow-overlay` solo
// en el modal, sin Anton (font-display) en datos, errores inline con role=alert.
import { FormEvent, useCallback, useEffect, useRef, useState } from "react";
import {
  snapshotCreate,
  snapshotList,
  snapshotRestore,
  vantaErrorMessage,
  type SnapshotInfo,
} from "../../vanta";
import { tp, tt, type DesktopLang } from "../../i18n";
import { connectionPrefs } from "../../store/connections";

const BTN_CANCEL =
  "press border-2 border-foreground bg-background px-3 py-1.5 label-tech";
const BTN_OK =
  "press border-2 border-foreground bg-neon px-3 py-1.5 label-tech font-bold text-background disabled:opacity-40";
const BTN_GHOST =
  "press border-2 border-foreground bg-background px-2 py-1 label-tech disabled:opacity-40";

/** Misma regla que el backend (snapshots.rs): charset path-safe. */
export function validateSnapshotName(name: string): string | null {
  if (name.length === 0 || name.length > 128) return "1..=128 caracteres";
  if (name === "." || name === ".." || name.includes("/") || name.includes("\\"))
    return "sin rutas ni `.` / `..`";
  if (!/^[A-Za-z0-9._-]+$/.test(name)) return "charset [A-Za-z0-9._-]";
  return null;
}

export const SNAPSHOT_RESTORE_SCOPE_ES =
  "Restaura solo data/ — los registros borrados después del snapshot NO vuelven.";

function fmtDate(ms: number | null): string {
  if (ms == null) return "—";
  try {
    return new Date(ms).toLocaleString();
  } catch {
    return "—";
  }
}

function fmtSize(bytes: number | null): string {
  if (bytes == null) return "—";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KiB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MiB`;
}

export default function SnapshotsTab({
  lang = connectionPrefs.get().lang ?? "es",
}: {
  lang?: DesktopLang;
}) {
  const [items, setItems] = useState<SnapshotInfo[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [createBusy, setCreateBusy] = useState(false);
  const [createError, setCreateError] = useState<string | null>(null);
  const [target, setTarget] = useState<SnapshotInfo | null>(null);
  const [typed, setTyped] = useState("");
  const [restoreBusy, setRestoreBusy] = useState(false);
  const [restoreError, setRestoreError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setItems(await snapshotList());
    } catch (e) {
      setError(vantaErrorMessage(e));
      setItems([]);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  useEffect(() => {
    if (target) {
      setTyped("");
      setRestoreError(null);
      inputRef.current?.focus();
      inputRef.current?.select();
    }
  }, [target]);

  useEffect(() => {
    if (!target) return;
    function onKey(e: KeyboardEvent) {
      if (e.key === "Escape") setTarget(null);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [target]);

  async function onCreate(e: FormEvent) {
    e.preventDefault();
    const trimmed = name.trim();
    const invalid = validateSnapshotName(trimmed);
    if (invalid || createBusy) {
      setCreateError(invalid ?? null);
      return;
    }
    setCreateBusy(true);
    setCreateError(null);
    setNotice(null);
    try {
      const created = await snapshotCreate(trimmed);
      setName("");
      setItems((prev) => [...prev, created]);
      setNotice(
        tp(lang, "snapshots.created", "snapshot creado: {n}", { n: created.name }),
      );
    } catch (err) {
      setCreateError(vantaErrorMessage(err));
    } finally {
      setCreateBusy(false);
    }
  }

  const mismatch = target != null && typed.trim() !== target.name;

  async function onRestore(e: FormEvent) {
    e.preventDefault();
    if (!target || mismatch || restoreBusy) return;
    setRestoreBusy(true);
    setRestoreError(null);
    try {
      const msg = await snapshotRestore(target.name, true);
      setTarget(null);
      setNotice(msg);
      await load();
    } catch (err) {
      setRestoreError(vantaErrorMessage(err));
    } finally {
      setRestoreBusy(false);
    }
  }

  const createInvalid = name.trim() === "" ? null : validateSnapshotName(name.trim());

  return (
    <div className="space-y-4">
      <section aria-label={tt(lang, "snapshots.createAria", "Crear snapshot")} className="panel-flat p-4">
        <div className="label-tech text-neon">
          {tt(lang, "snapshots.createTitle", "Nuevo snapshot")}
        </div>
        <form onSubmit={onCreate} className="mt-2 flex flex-wrap items-center gap-2">
          <input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={tt(lang, "snapshots.namePlaceholder", "pre-migracion") as string}
            aria-label={tt(lang, "snapshots.nameAria", "Nombre del snapshot") as string}
            className={`w-64 max-w-full border-2 px-3 py-1.5 text-sm ${
              createInvalid ? "border-red-500 bg-background" : "border-foreground bg-background"
            }`}
          />
          <button type="submit" disabled={createBusy || name.trim() === "" || !!createInvalid} className={BTN_OK}>
            {tt(lang, "snapshots.create", "crear")}
          </button>
          <button type="button" onClick={load} disabled={loading} className={BTN_GHOST}>
            {tt(lang, "snapshots.refresh", "actualizar")}
          </button>
        </form>
        {createInvalid && name.trim() !== "" && (
          <p role="alert" className="mt-1 label-tech text-red-500">
            {tp(lang, "snapshots.invalid", "nombre inválido: {r}", { r: createInvalid })}
          </p>
        )}
        {createError && (
          <p role="alert" className="mt-1 label-tech text-red-500">
            {createError}
          </p>
        )}
      </section>

      {error && (
        <p role="alert" className="panel-flat px-3 py-2 label-tech text-red-500">
          {error}
        </p>
      )}
      {notice && (
        <p role="status" className="panel-flat px-3 py-2 text-sm">
          {notice}
        </p>
      )}

      <section aria-label={tt(lang, "snapshots.listAria", "Snapshots")} className="panel-flat p-4">
        <div className="label-tech text-neon">
          {tt(lang, "snapshots.listTitle", "Snapshots")}
          {items.length > 0 ? ` (${items.length})` : ""}
        </div>
        <p className="mt-1 label-tech text-muted-foreground">{SNAPSHOT_RESTORE_SCOPE_ES}</p>
        {loading ? (
          <div className="mt-3 space-y-2" role="status" aria-label="cargando snapshots">
            {[0, 1].map((i) => (
              <div key={i} className="h-9 animate-pulse border-2 border-foreground bg-muted" />
            ))}
          </div>
        ) : items.length === 0 ? (
          <p className="mt-2 text-sm text-muted-foreground">
            {tt(lang, "snapshots.empty", "sin snapshots — creá el primero arriba")}
          </p>
        ) : (
          <ul className="mt-3 space-y-2">
            {items.map((s) => (
              <li
                key={s.name}
                className="flex flex-wrap items-center gap-x-3 gap-y-1 border-2 border-foreground bg-background px-3 py-2"
              >
                <span className="text-sm font-semibold">{s.name}</span>
                <span className="label-tech text-muted-foreground">
                  {fmtDate(s.created_at_ms)} · {fmtSize(s.size_bytes)}
                </span>
                <button
                  type="button"
                  onClick={() => setTarget(s)}
                  className={`${BTN_GHOST} ml-auto`}
                  aria-label={`restaurar ${s.name}`}
                >
                  {tt(lang, "snapshots.restore", "restaurar")}
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>

      {target && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-background/80 p-4"
          onClick={() => (restoreBusy ? undefined : setTarget(null))}
        >
          <form
            role="dialog"
            aria-modal="true"
            aria-label={tt(lang, "snapshots.confirmAria", "Confirmar restauración") as string}
            onSubmit={onRestore}
            onClick={(e) => e.stopPropagation()}
            className="w-full max-w-sm border-2 border-foreground bg-card p-5 shadow-overlay"
          >
            <div className="label-tech text-neon">
              {tt(lang, "snapshots.confirmKicker", "acción destructiva")}
            </div>
            <div className="mt-1 text-lg font-bold">
              {tt(lang, "snapshots.confirmTitle", "Restaurar snapshot")}: {target.name}
            </div>
            <p className="mt-2 text-sm">
              {tt(
                lang,
                "snapshots.confirmBody",
                "Reemplaza la base activa con este snapshot. Escribí el nombre exacto para habilitar el botón.",
              )}
            </p>
            <p className="mt-2 text-sm font-semibold">{SNAPSHOT_RESTORE_SCOPE_ES}</p>
            <input
              ref={inputRef}
              value={typed}
              onChange={(e) => setTyped(e.target.value)}
              placeholder={target.name}
              aria-label={tt(lang, "snapshots.confirmInputAria", "Escribí el nombre del snapshot") as string}
              className={`mt-3 w-full border-2 px-3 py-1.5 text-sm ${
                mismatch && typed !== ""
                  ? "border-red-500 bg-background"
                  : "border-foreground bg-background"
              }`}
            />
            {mismatch && typed !== "" && (
              <p role="alert" className="mt-1 label-tech text-red-500">
                {tt(lang, "snapshots.mismatch", "no coincide — esta acción es destructiva")}
              </p>
            )}
            {restoreError && (
              <p role="alert" className="mt-1 label-tech text-red-500">
                {restoreError}
              </p>
            )}
            <div className="mt-4 flex justify-end gap-2">
              <button type="button" onClick={() => setTarget(null)} className={BTN_CANCEL}>
                {tt(lang, "snapshots.cancel", "cancelar")}
              </button>
              <button type="submit" disabled={mismatch || restoreBusy} className={BTN_OK}>
                {tt(lang, "snapshots.confirm", "restaurar")}
              </button>
            </div>
          </form>
        </div>
      )}
    </div>
  );
}
