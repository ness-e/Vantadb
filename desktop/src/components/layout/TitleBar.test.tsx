// P1-6a2: the chrome renders outside Tauri (isEmbedded → win() is null) and
// never throws; controls carry accessible names.
import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { TitleBar } from "./TitleBar";

describe("TitleBar", () => {
  it("renders the product name and the three window controls", () => {
    render(<TitleBar />);
    expect(screen.getByText("VantaDB Studio")).toBeDefined();
    // Default lang is es (no stored preference in a fresh jsdom).
    expect(screen.getByRole("button", { name: "Minimizar" })).toBeDefined();
    expect(screen.getByRole("button", { name: "Maximizar / restaurar" })).toBeDefined();
    expect(screen.getByRole("button", { name: "Cerrar" })).toBeDefined();
  });

  it("shows the windowed glyph when there is no Tauri window", () => {
    render(<TitleBar />);
    expect(screen.getByRole("button", { name: "Maximizar / restaurar" }).textContent).toBe("□");
  });

  it("clicking controls without a window is a no-op (no throw)", () => {
    render(<TitleBar />);
    for (const name of ["Minimizar", "Maximizar / restaurar", "Cerrar"]) {
      (screen.getByRole("button", { name }) as HTMLButtonElement).click();
    }
  });
});
