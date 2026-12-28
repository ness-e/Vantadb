// P1-6a: the boundary catches a throwing child and offers recovery.
import { describe, expect, it, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { ErrorBoundary } from "./ErrorBoundary";

function Bomb(): never {
  throw new Error("boom-test");
}

describe("ErrorBoundary", () => {
  it("renders children when nothing throws", () => {
    render(
      <ErrorBoundary>
        <span>fine</span>
      </ErrorBoundary>,
    );
    expect(screen.getByText("fine")).toBeDefined();
  });

  it("renders the fallback with diagnostics and recovery actions on a throw", () => {
    const err = vi.spyOn(console, "error").mockImplementation(() => {});
    render(
      <ErrorBoundary>
        <Bomb />
      </ErrorBoundary>,
    );
    expect(screen.getByRole("alert")).toBeDefined();
    expect(screen.getByText("ALGO SE ROMPIÓ")).toBeDefined();
    expect(screen.getByText("Recargar")).toBeDefined();
    expect(screen.getByText("Copiar diagnóstico")).toBeDefined();
    // Diagnostics name the error so a report is actionable.
    expect(screen.getByText(/boom-test/)).toBeDefined();
    err.mockRestore();
  });

  it("reload button calls window.location.reload", () => {
    const err = vi.spyOn(console, "error").mockImplementation(() => {});
    const reload = vi.fn();
    Object.defineProperty(window, "location", { value: { reload }, writable: true });
    render(
      <ErrorBoundary>
        <Bomb />
      </ErrorBoundary>,
    );
    fireEvent.click(screen.getByText("Recargar"));
    expect(reload).toHaveBeenCalledTimes(1);
    err.mockRestore();
  });
});
