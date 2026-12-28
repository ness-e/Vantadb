// CrashNotice: silent on clean starts, actionable when a report exists.
import { describe, expect, it, vi } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { CrashNotice } from "./CrashNotice";

vi.mock("../../lib/crash", async (importOriginal) => {
  const mod = await importOriginal<typeof import("../../lib/crash")>();
  return { ...mod, crashTake: vi.fn() };
});

import { crashTake } from "../../lib/crash";

const mockedTake = vi.mocked(crashTake);

describe("CrashNotice", () => {
  it("renders nothing on a clean start", async () => {
    mockedTake.mockResolvedValue([]);
    const { container } = render(<CrashNotice />);
    await waitFor(() => expect(mockedTake).toHaveBeenCalled());
    expect(container.firstChild).toBeNull();
  });

  it("shows the report with copy + dismiss actions", async () => {
    mockedTake.mockResolvedValue([{ name: "vantadb-crash-1.log", content: "boom" }]);
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, writable: true });
    render(<CrashNotice />);
    expect(await screen.findByRole("alert")).toBeDefined();
    expect(screen.getByText(/boom/)).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: "Copiar diagnóstico" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(expect.stringContaining("boom")));
    expect(screen.getByRole("button", { name: "¡Copiado!" })).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: "Descartar aviso de cierre inesperado" }));
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
