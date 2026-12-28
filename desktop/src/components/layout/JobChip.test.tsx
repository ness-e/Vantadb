// JobChip: count button toggles the popover; cancel calls through.
import { describe, expect, it, vi } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { JobChip } from "./JobChip";
import { jobCancel } from "../../lib/jobs";

vi.mock("../../lib/jobs", async (importOriginal) => {
  const mod = await importOriginal<typeof import("../../lib/jobs")>();
  return { ...mod, jobCancel: vi.fn() };
});

const mockedCancel = vi.mocked(jobCancel);

function job(over: object = {}) {
  return {
    id: 1,
    kind: "ingest_batch",
    status: "running",
    done: 4,
    total: 10,
    phase: "chunk 2/5",
    ...over,
  };
}

describe("JobChip", () => {
  it("renders nothing without jobs", () => {
    const { container } = render(<JobChip jobs={[]} lang="es" />);
    expect(container.firstChild).toBeNull();
  });

  it("expands to progress + cancel, and cancel calls through", async () => {
    mockedCancel.mockResolvedValueOnce(true);
    const onChanged = vi.fn();
    render(<JobChip jobs={[job()]} lang="es" onChanged={onChanged} />);
    fireEvent.click(screen.getByRole("button", { name: "Trabajos en curso" }));
    const dialog = screen.getByRole("dialog", { name: "Trabajos en curso" });
    expect(dialog).toBeDefined();
    expect(dialog.textContent).toContain("chunk 2/5");

    const bar = screen.getByRole("progressbar");
    expect(bar.getAttribute("aria-valuenow")).toBe("4");
    expect(bar.getAttribute("aria-valuemax")).toBe("10");

    fireEvent.click(screen.getByRole("button", { name: "Cancelar ingest_batch" }));
    await waitFor(() => expect(mockedCancel).toHaveBeenCalledWith(1));
    await waitFor(() => expect(onChanged).toHaveBeenCalledTimes(1));

    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
