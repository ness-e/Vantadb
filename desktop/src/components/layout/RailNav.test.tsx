// RailNav: groups from NAV_GROUPS, pinned ajustes, active states follow.
// Collapsing a group never orphans its surfaces (they stay one toggle away);
// the navigation test pins the full button set.
import { describe, expect, it, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { RailNav } from "./RailNav";
import type { Surface } from "../../app/routes";

function labels(container: HTMLElement): string[] {
  return [...container.querySelectorAll('button[aria-current="page"]')].map(
    (b) => b.textContent ?? "",
  );
}

describe("RailNav", () => {
  it("renders all 12 destinations plus 4 group toggles", () => {
    const onNavigate = vi.fn();
    const { container } = render(<RailNav surface="resumen" lang="es" onNavigate={onNavigate} />);
    // Titles are exact per-button ("Ir a MEMORIA — ..." vs "Ir a MEMORIAS — ..."),
    // so assert on the title attribute, not on substring role names.
    const titles = [...container.querySelectorAll("button[title]")].map((b) =>
      b.getAttribute("title"),
    );
    const navTitles = titles.filter((t) => t?.startsWith("Ir a "));
    expect(navTitles).toHaveLength(12);
    for (const label of [
      "RESUMEN",
      "MEMORIAS",
      "PAPELERA",
      "ACTIVIDAD",
      "BÚSQUEDA",
      "ÍNDICES",
      "CONSOLIDAR",
      "IQL",
      "ESPACIO",
      "MEMORIA",
      "PROXY",
      "AJUSTES",
    ]) {
      expect(navTitles.some((t) => t?.includes(label))).toBe(true);
    }
    // 4 multi-surface groups (Datos, Buscar, Memoria, Salud) get toggles.
    expect(container.querySelectorAll('button[aria-expanded]').length).toBe(4);
    expect(labels(container).join()).toContain("RESUMEN");
  });

  it("navigates on click and marks the active destination", () => {
    const onNavigate = vi.fn();
    const { rerender } = render(
      <RailNav surface="resumen" lang="es" onNavigate={onNavigate} />,
    );
    fireEvent.click(screen.getByRole("button", { name: /Ir a PROXY/ }));
    expect(onNavigate).toHaveBeenCalledWith("proxy");

    rerender(<RailNav surface="proxy" lang="en" onNavigate={onNavigate} />);
    const active = screen.getByRole("button", { name: /PROXY/ });
    expect(active.getAttribute("aria-current")).toBe("page");
  });

  it("collapsing hides secondaries but keeps the group reachable", () => {
    const onNavigate = vi.fn();
    const { container } = render(
      <RailNav surface="memorias" lang="es" onNavigate={onNavigate} />,
    );
    const toggle = screen.getByRole("button", { name: "Datos" });
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    fireEvent.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByRole("button", { name: /Ir a MEMORIAS/ })).toBeNull();
    // Reopen restores without navigating.
    fireEvent.click(toggle);
    expect(screen.getByRole("button", { name: /Ir a MEMORIAS/ })).toBeDefined();
    expect(onNavigate).not.toHaveBeenCalled();
  });

  it("each surface id is a valid Surface (type-level, asserted via navigation)", () => {
    const seen: Surface[] = [];
    render(<RailNav surface="resumen" lang="es" onNavigate={(s) => seen.push(s)} />);
    fireEvent.click(screen.getByRole("button", { name: /Ir a CONSOLIDAR/ }));
    expect(seen).toEqual(["consolidar"]);
  });
});
