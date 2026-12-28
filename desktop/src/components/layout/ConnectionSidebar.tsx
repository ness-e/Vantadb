// ConnectionSidebar (P3-5 split): favorites + namespaces below the rail.
// Extracted verbatim from WorkspaceShell (same markup/classes/selectors —
// e2e untouched); the shell keeps state + actions and passes them down.
// Namespace clicks scope MEMORIAS via ?ns= (P4 consumes the scope; until
// then the URL carries the intent without changing the grid).
import { Pencil, Trash2 } from "lucide-react";
import { tp, tt, type DesktopLang } from "../../i18n";
import { favoritesStore, type Favorite } from "../../store/favorites";
import type { NamespaceCount } from "../../entities/namespace/useNamespaceCounts";
import type { NsDialog } from "./NamespaceDialog";

export function ConnectionSidebar({
  lang,
  namespaces,
  favorites,
  hasActive,
  onOpenFavorite,
  onBrowseNamespace,
  onNamespaceDialog,
}: {
  lang: DesktopLang;
  namespaces: NamespaceCount[];
  favorites: Favorite[];
  hasActive: boolean;
  onOpenFavorite: (fav: Favorite) => void;
  onBrowseNamespace: (name: string) => void;
  onNamespaceDialog: (req: NsDialog) => void;
}) {
  return (
    <>
      {/* VS-17: favoritos persistidos (ns o ns/key) — slice aditivo. */}
      <div className="mt-6 label-tech text-muted-foreground">
        {tt(lang, "shell.favorites", "Favoritos")}
      </div>
      <div className="mt-2 space-y-2">
        {favorites.length === 0 ? (
          <p className="font-tech text-xs text-muted-foreground">
            {tt(lang, "shell.noFavorites", "sin favoritos — usá ★")}
          </p>
        ) : (
          favorites.map((f) => {
            const label = f.key ? `${f.namespace}/${f.key}` : f.namespace;
            return (
              <div key={`${f.namespace}:${f.key ?? ""}`} className="flex items-stretch gap-1">
                <button
                  type="button"
                  onClick={() => onOpenFavorite(f)}
                  className="press flex flex-1 items-center gap-2 border-2 border-foreground bg-background px-3 py-2 text-left text-sm"
                  title={tp(lang, "shell.openLabel", "Abrir {label}", { label })}
                  aria-label={tp(lang, "shell.openLabel", "Abrir {label}", { label })}
                >
                  <span className="text-neon">★</span>
                  <span className="truncate">{label}</span>
                </button>
                <button
                  type="button"
                  onClick={() => favoritesStore.toggle(f.namespace, f.key)}
                  className="press flex w-9 items-center justify-center border-2 border-foreground text-xs"
                  title={tp(lang, "shell.removeFavLabel", "Quitar {label} de favoritos", {
                    label,
                  })}
                  aria-label={tp(lang, "shell.removeFavLabel", "Quitar {label} de favoritos", {
                    label,
                  })}
                >
                  ✕
                </button>
              </div>
            );
          })
        )}
      </div>

      <div className="mt-6 flex items-center justify-between">
        <span className="label-tech text-muted-foreground">
          {tt(lang, "shell.namespaces", "Namespaces")}
        </span>
        <button
          type="button"
          onClick={() => onNamespaceDialog({ mode: "create" })}
          disabled={!hasActive}
          className="press flex h-8 w-8 items-center justify-center border-2 border-foreground text-sm leading-none"
          title={
            hasActive
              ? tt(lang, "shell.createNsTitle", "Crear namespace vacío")
              : tt(lang, "shell.connectBackendFirst", "Conectá un backend primero")
          }
          aria-label={tt(lang, "shell.createNs", "Crear namespace")}
        >
          +
        </button>
      </div>
      <div className="mt-2 space-y-2">
        {namespaces.length === 0 ? (
          <p className="font-tech text-xs text-muted-foreground">
            {tt(lang, "shell.noNamespaces", "sin registros")}
          </p>
        ) : (
          namespaces.map((n) => {
            const fav = favoritesStore.isFavorite(n.name, null);
            return (
              <div key={n.name} className="group flex items-stretch gap-1">
                <button
                  type="button"
                  onClick={() => onBrowseNamespace(n.name)}
                  className="press flex min-w-0 flex-1 items-center justify-between gap-2 border-2 border-foreground bg-background px-3 py-2 text-left text-sm"
                  title={tp(lang, "shell.seeInMemories", "Ver {name} en MEMORIAS", {
                    name: n.name,
                  })}
                  aria-label={tp(lang, "shell.seeInMemories", "Ver {name} en MEMORIAS", {
                    name: n.name,
                  })}
                >
                  <span className="truncate">{n.name}</span>
                  <span className="text-sm font-bold tnum leading-none">{n.count}</span>
                </button>
                {/* DESKTOP-32: renombrar / borrar con confirmación + undo.
                    Acciones reveladas al hover/focus: el nombre respira y
                    la fila no compite con los iconos (visual-critique). */}
                <button
                  type="button"
                  onClick={() => onNamespaceDialog({ mode: "rename", name: n.name })}
                  className="press flex w-9 items-center justify-center border-2 border-foreground bg-background text-xs opacity-0 transition-opacity focus-visible:opacity-100 group-hover:opacity-100"
                  title={tp(lang, "shell.renameNs", "Renombrar {name}", { name: n.name })}
                  aria-label={tp(lang, "shell.renameNs", "Renombrar {name}", { name: n.name })}
                >
                  <Pencil className="h-3.5 w-3.5" strokeWidth={1.75} />
                </button>
                <button
                  type="button"
                  onClick={() => onNamespaceDialog({ mode: "delete", name: n.name })}
                  className="press flex w-9 items-center justify-center border-2 border-foreground bg-background text-xs opacity-0 transition-opacity focus-visible:opacity-100 group-hover:opacity-100"
                  title={tp(
                    lang,
                    "shell.deleteNsGoesTrash",
                    "Borrar {name} (va a la papelera)",
                    { name: n.name },
                  )}
                  aria-label={tp(lang, "shell.deleteNs", "Borrar {name}", { name: n.name })}
                >
                  <Trash2 className="h-3.5 w-3.5" strokeWidth={1.75} />
                </button>
                <button
                  type="button"
                  onClick={() => favoritesStore.toggle(n.name, null)}
                  aria-pressed={fav}
                  className={`press flex w-9 items-center justify-center border-2 border-foreground text-sm transition-opacity focus-visible:opacity-100 group-hover:opacity-100 ${
                    fav ? "bg-neon text-background" : "bg-background opacity-0"
                  }`}
                  title={
                    fav
                      ? tp(lang, "shell.removeFromFav", "Quitar {name} de favoritos", {
                          name: n.name,
                        })
                      : tp(lang, "shell.addToFav", "Agregar {name} a favoritos", {
                          name: n.name,
                        })
                  }
                  aria-label={
                    fav
                      ? tp(lang, "shell.removeFromFav", "Quitar {name} de favoritos", {
                          name: n.name,
                        })
                      : tp(lang, "shell.addToFav", "Agregar {name} a favoritos", {
                          name: n.name,
                        })
                  }
                >
                  ★
                </button>
              </div>
            );
          })
        )}
      </div>
    </>
  );
}
