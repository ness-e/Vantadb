// CapabilityGate: satisfied passes through, unsatisfied blocks + explains.
import { describe, expect, it, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { CapabilityGate, CapabilityNote } from "./CapabilityGate";

describe("CapabilityGate", () => {
  it("renders children untouched when satisfied", () => {
    const onClick = vi.fn();
    render(
      <CapabilityGate met reason="r">
        <button type="button" onClick={onClick}>
          go
        </button>
      </CapabilityGate>,
    );
    fireEvent.click(screen.getByRole("button", { name: "go" }));
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("swallows activation and exposes the reason when unsatisfied", () => {
    const onClick = vi.fn();
    const { container } = render(
      <CapabilityGate met={false} reason="solo en escritorio">
        <button type="button" onClick={onClick}>
          go
        </button>
      </CapabilityGate>,
    );
    const gated = container.querySelector('[data-capability-gated="true"]');
    expect(gated).not.toBeNull();
    expect(gated?.getAttribute("aria-disabled")).toBe("true");
    expect(gated?.getAttribute("title")).toBe("solo en escritorio");
    fireEvent.click(screen.getByRole("button", { name: "go" }));
    expect(onClick).not.toHaveBeenCalled();
  });

  it("CapabilityNote renders title, body and action", () => {
    render(<CapabilityNote title="T" body="B" action="A" />);
    expect(screen.getByText("T")).toBeDefined();
    expect(screen.getByText("B")).toBeDefined();
    expect(screen.getByText("A")).toBeDefined();
  });
});
