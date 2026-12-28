// P7-4: flujo SnapshotsTab con bridge mockeado (crear/listar/restaurar).
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import SnapshotsTab, { SNAPSHOT_RESTORE_SCOPE_ES } from "./SnapshotsTab";

const mocks = vi.hoisted(() => ({
  snapshotCreate: vi.fn(),
  snapshotList: vi.fn(),
  snapshotRestore: vi.fn(),
}));

vi.mock("../../vanta", () => ({
  ...mocks,
  vantaErrorMessage: (e: unknown) => String(e),
}));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const SNAP = {
  name: "pre-mig",
  path: "C:/data/snapshots/pre-mig",
  created_at_ms: 1_700_000_000_000,
  size_bytes: 2048,
};

describe("SnapshotsTab (P7-4)", () => {
  it("lista, crea y restaura con confirmación tipeada", async () => {
    mocks.snapshotList.mockResolvedValue([SNAP]);
    mocks.snapshotCreate.mockResolvedValue({
      name: "nuevo",
      path: "C:/data/snapshots/nuevo",
      created_at_ms: null,
      size_bytes: null,
    });
    mocks.snapshotRestore.mockResolvedValue("restored snapshot 'pre-mig'");

    render(<SnapshotsTab />);

    // Listar al montar.
    expect(await screen.findByText("pre-mig")).toBeTruthy();
    expect(mocks.snapshotList).toHaveBeenCalledTimes(1);
    // Aviso FIND-287 visible sin abrir el modal.
    expect(screen.getByText(SNAPSHOT_RESTORE_SCOPE_ES)).toBeTruthy();

    // Crear: nombre válido → bridge con el nombre exacto.
    fireEvent.change(screen.getByLabelText("Nombre del snapshot"), {
      target: { value: "nuevo" },
    });
    fireEvent.click(screen.getByRole("button", { name: "crear" }));
    await waitFor(() =>
      expect(mocks.snapshotCreate).toHaveBeenLastCalledWith("nuevo"),
    );
    expect(await screen.findByText("nuevo")).toBeTruthy();

    // Nombre inválido → error inline, sin llamada.
    mocks.snapshotCreate.mockClear();
    fireEvent.change(screen.getByLabelText("Nombre del snapshot"), {
      target: { value: "con espacio" },
    });
    expect(screen.getByRole("alert")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "crear" }));
    expect(mocks.snapshotCreate).not.toHaveBeenCalled();

    // Restaurar: el botón queda deshabilitado hasta tipear el nombre exacto.
    fireEvent.click(screen.getByRole("button", { name: "restaurar pre-mig" }));
    const dialog = await screen.findByRole("dialog");
    expect(dialog.textContent).toContain(SNAPSHOT_RESTORE_SCOPE_ES);
    const confirm = dialog.querySelector('button[type="submit"]') as HTMLButtonElement;
    expect(confirm.disabled).toBe(true);
    fireEvent.change(within(dialog).getByLabelText("Escribí el nombre del snapshot"), {
      target: { value: "otro" },
    });
    expect(confirm.disabled).toBe(true);
    fireEvent.change(within(dialog).getByLabelText("Escribí el nombre del snapshot"), {
      target: { value: "pre-mig" },
    });
    expect(confirm.disabled).toBe(false);
    fireEvent.click(confirm);
    await waitFor(() =>
      expect(mocks.snapshotRestore).toHaveBeenLastCalledWith("pre-mig", true),
    );
    await waitFor(() =>
      expect(screen.getByText("restored snapshot 'pre-mig'")).toBeTruthy(),
    );
  });

  it("error de listado inline con role=alert", async () => {
    mocks.snapshotList.mockRejectedValue(new Error("sin backend"));
    render(<SnapshotsTab />);
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.getByRole("alert").textContent).toContain("sin backend");
  });
});
