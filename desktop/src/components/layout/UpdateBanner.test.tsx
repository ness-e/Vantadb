// UpdateBanner: quiet when there is nothing to say, dismissible on error.
import { describe, expect, it, vi } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { UpdateBanner } from "./UpdateBanner";

vi.mock("../../lib/updater", async (importOriginal) => {
  const mod = await importOriginal<typeof import("../../lib/updater")>();
  return { ...mod, checkForUpdates: vi.fn() };
});

import { checkForUpdates } from "../../lib/updater";

const mockedCheck = vi.mocked(checkForUpdates);

describe("UpdateBanner", () => {
  it("renders nothing when already up-to-date (web build: null)", async () => {
    mockedCheck.mockResolvedValue(null);
    const { container } = render(<UpdateBanner />);
    await waitFor(() => expect(mockedCheck).toHaveBeenCalled());
    expect(container.firstChild).toBeNull();
  });

  it("shows a dismissible error when the check fails", async () => {
    mockedCheck.mockRejectedValue(new Error("no endpoint"));
    render(<UpdateBanner />);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toMatch(/no endpoint/);
    fireEvent.click(screen.getByRole("button", { name: "Descartar aviso de actualización" }));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("offers download+install when an update is available", async () => {
    mockedCheck.mockResolvedValue({ version: "0.2.0", notes: null });
    render(<UpdateBanner />);
    expect(await screen.findByText("0.2.0")).toBeDefined();
    expect(screen.getByRole("button", { name: "Descargar e instalar" })).toBeDefined();
  });
});
