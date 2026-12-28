// shared/ui seed: NavButton keeps the SideButton contract; StatusDot always
// pairs colour with text.
import { describe, expect, it, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { NavButton, StatusDot } from "./primitives";

describe("NavButton", () => {
  it("marks the active destination as current page", () => {
    const onClick = vi.fn();
    const { rerender } = render(
      <NavButton icon="X" label="L" title="T" active={false} onClick={onClick} />,
    );
    const btn = screen.getByRole("button", { name: "T" });
    expect(btn.getAttribute("aria-current")).toBeNull();
    fireEvent.click(btn);
    expect(onClick).toHaveBeenCalledTimes(1);
    rerender(<NavButton icon="X" label="L" title="T" active onClick={onClick} />);
    expect(screen.getByRole("button", { name: "T" }).getAttribute("aria-current")).toBe("page");
  });
});

describe("StatusDot", () => {
  it("renders dot plus words for every tone", () => {
    for (const tone of ["ok", "warn", "bad", "idle"] as const) {
      const { unmount } = render(<StatusDot tone={tone} label={`st-${tone}`} />);
      expect(screen.getByText(`st-${tone}`)).toBeDefined();
      unmount();
    }
  });
});
