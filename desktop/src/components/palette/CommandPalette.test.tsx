// P3-7 palette v2: destinos agrupados (NAV_GROUPS), recientes primero,
// `?` mapa de atajos, registros vivos con debounce, Esc cierra.
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import CommandPalette, {
  PALETTE_RECENTS_KEY,
  readPaletteRecents,
} from "./CommandPalette";

const mocks = vi.hoisted(() => ({
  list: vi.fn(),
  search: vi.fn(),
}));

// FIND-63: stub localStorage en memoria POR ARCHIVO (Node ≥26 sin
// --localstorage-file → undefined; no config global).
if (typeof (globalThis as { localStorage?: unknown }).localStorage === "undefined") {
  const __p3map = new Map<string, string>();
  (globalThis as Record<string, unknown>).localStorage = {
    getItem: (k: string) => __p3map.get(String(k)) ?? null,
    setItem: (k: string, v: string) => void __p3map.set(String(k), String(v)),
    removeItem: (k: string) => void __p3map.delete(String(k)),
    clear: () => __p3map.clear(),
    key: () => null,
    length: 0,
  } satisfies Storage;
}

vi.mock("../../vanta", () => ({
  list: mocks.list,
  search: mocks.search,
  vantaErrorMessage: (e: unknown) => String(e),
}));

const noop = () => {};

function baseProps(over: Record<string, unknown> = {}) {
  return {
    open: true,
    onOpenChange: vi.fn(),
    namespaces: [{ name: "docs", count: 3 }],
    dark: false,
    activeConnection: null,
    onNavigate: vi.fn(),
    onSearch: vi.fn(),
    onToggleTheme: vi.fn(),
    onUndo: vi.fn(),
    onDelete: vi.fn(),
    onOpenRecord: vi.fn(),
    onError: vi.fn(),
    favorites: [],
    onOpenFavorite: vi.fn(),
    history: [],
    onClearHistory: vi.fn(),
    proxyConfigured: false,
    lang: "es" as const,
    ...over,
  };
}

function headings(): string[] {
  // Radix Dialog portea al body: los headings no están en `container`.
  return [...document.querySelectorAll("[cmdk-group-heading]")].map(
    (h) => h.textContent ?? "",
  );
}

beforeEach(() => {
  localStorage.clear();
  // cmdk necesita ResizeObserver (ausente en jsdom) — stub no-op.
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  mocks.list.mockResolvedValue([]);
  mocks.search.mockResolvedValue([]);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

describe("CommandPalette v2", () => {
  it("agrupa destinos por NAV_GROUPS (Datos/Buscar/… + Sistema)", () => {
    render(<CommandPalette {...baseProps()} />);
    const h = headings();
    // Sin proxy: el grupo Agentes (solo PROXY) no se renderiza — sin huérfanos.
    for (const g of ["Resumen", "Datos", "Buscar", "Grafo", "Recuerdos", "Salud", "Sistema"]) {
      expect(h, `grupo ${g}`).toContain(g);
    }
    expect(h).not.toContain("Agentes");
    // 12 destinos: uno por surface (proxy oculto sin proxyConfigured).
    expect(screen.getByText("MEMORIAS")).toBeTruthy();
    expect(screen.getByText("AJUSTES")).toBeTruthy();
    expect(screen.queryByText("PROXY")).toBeNull();
  });

  it("muestra PROXY solo con proxyConfigured", () => {
    const { unmount } = render(<CommandPalette {...baseProps()} />);
    expect(screen.queryByText("PROXY")).toBeNull();
    unmount();
    render(<CommandPalette {...baseProps({ proxyConfigured: true })} />);
    expect(screen.getByText("PROXY")).toBeTruthy();
    expect(headings()).toContain("Agentes");
  });

  it("`?` muestra el mapa de atajos en vez de comandos", () => {
    render(<CommandPalette {...baseProps()} />);
    const input = screen.getByPlaceholderText(/Escribí un comando/);
    fireEvent.change(input, { target: { value: "?" } });
    expect(headings()).toContain("Atajos de teclado (?)");
    expect(screen.getByText("Ctrl/⌘+K")).toBeTruthy();
    expect(screen.getByText("Abrir el resultado marcado")).toBeTruthy();
    expect(mocks.search).not.toHaveBeenCalled();
  });

  it("recientes primero: navegar deja el destino en Recientes al reabrir", () => {
    const onNavigate = vi.fn();
    const { unmount } = render(<CommandPalette {...baseProps({ onNavigate })} />);
    fireEvent.click(screen.getByText("MEMORIAS"));
    expect(onNavigate).toHaveBeenCalledWith("memorias");
    expect(readPaletteRecents()).toHaveLength(1);
    unmount();

    render(<CommandPalette {...baseProps()} />);
    expect(headings()[0]).toBe("Recientes");
    expect(screen.getByText("↺ MEMORIAS")).toBeTruthy();
    expect(localStorage.getItem(PALETTE_RECENTS_KEY)).toContain("memorias");
  });

  it("búsqueda viva con debounce: llama search() y abre el registro", async () => {
    mocks.search.mockResolvedValue([
      { id: "k1", namespace: "docs", text: "hola mundo", score: 0.9 },
    ]);
    const onOpenRecord = vi.fn();
    render(<CommandPalette {...baseProps({ onOpenRecord })} />);
    fireEvent.change(screen.getByPlaceholderText(/Escribí un comando/), {
      target: { value: "hola" },
    });
    // Debounce: sin llamada inmediata.
    expect(mocks.search).not.toHaveBeenCalled();
    const hit = await screen.findByText("docs/k1", {}, { timeout: 3000 });
    expect(mocks.search).toHaveBeenCalledWith({ query: "hola", top_k: 8 });
    fireEvent.click(hit);
    expect(onOpenRecord).toHaveBeenCalledWith("docs", "k1");
    // El registro queda en recientes.
    expect(readPaletteRecents()[0]).toMatchObject({ kind: "record", ns: "docs", key: "k1" });
  });

  it("sin onOpenRecord el registro cae a onSearch(ns/key)", async () => {
    mocks.search.mockResolvedValue([
      { id: "k2", namespace: "docs", text: "otro texto", score: 0.5 },
    ]);
    const onSearch = vi.fn();
    const { onOpenRecord: _drop, ...rest } = baseProps({ onSearch });
    render(<CommandPalette {...rest} />);
    fireEvent.change(screen.getByPlaceholderText(/Escribí un comando/), {
      target: { value: "otro" },
    });
    const hit = await screen.findByText("docs/k2", {}, { timeout: 3000 });
    fireEvent.click(hit);
    expect(onSearch).toHaveBeenCalledWith("docs/k2");
  });

  it("Esc cierra la palette (↑↓/Enter los resuelve cmdk nativo)", () => {
    const onOpenChange = vi.fn();
    render(<CommandPalette {...baseProps({ onOpenChange })} />);
    fireEvent.keyDown(document, { key: "Escape" });
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it("respeta Evolución A: sin border-4 ni Anton en el CSS del dialog", () => {
    const { container } = render(<CommandPalette {...baseProps()} />);
    const style = container.querySelector("style")?.textContent ?? "";
    const dialog = document.querySelector(".vcmd-dialog");
    expect(dialog?.className).toContain("panel-flat");
    expect(dialog?.className).toContain("shadow-overlay");
    expect(style).not.toContain("border-4");
    expect(style).not.toContain("border: 4px");
    expect(style).not.toContain("font-anton");
    // Overlines con el lenguaje de `label-tech` (Space Mono 11px uppercase).
    expect(style).toContain("var(--font-space-mono)");
    expect(style).toContain("text-transform: uppercase");
  });
});
