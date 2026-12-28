// ConnectionSidebar: rows render, actions dispatch with the right payloads.
import { describe, expect, it, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { ConnectionSidebar } from "./ConnectionSidebar";

const NS = [{ name: "docs", count: 12 }];
const FAVS = [{ namespace: "docs", key: null }];

function props(over: object = {}) {
  return {
    lang: "es" as const,
    namespaces: NS,
    favorites: FAVS,
    hasActive: true,
    onOpenFavorite: vi.fn(),
    onBrowseNamespace: vi.fn(),
    onNamespaceDialog: vi.fn(),
    ...over,
  };
}

describe("ConnectionSidebar", () => {
  it("opens favorites and browses namespaces with scope", () => {
    const p = props();
    render(<ConnectionSidebar {...p} />);
    fireEvent.click(screen.getByRole("button", { name: "Abrir docs" }));
    expect(p.onOpenFavorite).toHaveBeenCalledWith(FAVS[0]);
    fireEvent.click(screen.getByRole("button", { name: /Ver docs en MEMORIAS/ }));
    expect(p.onBrowseNamespace).toHaveBeenCalledWith("docs");
  });

  it("dialog actions carry mode + name", () => {
    const p = props();
    render(<ConnectionSidebar {...p} />);
    fireEvent.click(screen.getByRole("button", { name: "Crear namespace" }));
    expect(p.onNamespaceDialog).toHaveBeenCalledWith({ mode: "create" });
    fireEvent.click(screen.getByRole("button", { name: "Renombrar docs" }));
    expect(p.onNamespaceDialog).toHaveBeenCalledWith({ mode: "rename", name: "docs" });
  });

  it("empty states and disabled create without backend", () => {
    const { rerender } = render(<ConnectionSidebar {...props()} />);
    expect(screen.queryByText("sin registros")).toBeNull();
    rerender(<ConnectionSidebar {...props({ namespaces: [], favorites: [], hasActive: false })} />);
    expect(screen.getByText("sin registros")).toBeDefined();
    expect(screen.getByText(/sin favoritos/)).toBeDefined();
    expect(screen.getByRole("button", { name: "Crear namespace" })).toHaveProperty("disabled", true);
  });
});
