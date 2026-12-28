// shared/ui primitives: variants render, interactions dispatch (zag state
// machines settle asynchronously — interact, then waitFor).
import { describe, expect, it, vi } from "vitest";
import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Button } from "./Button";
import { TextInput } from "./TextInput";
import { Check, Toggle } from "./Check";
import { Picker } from "./Picker";
import { TabSet } from "./TabSet";
import { Modal } from "./Modal";
import { Meter } from "./Meter";

describe("Button", () => {
  it("renders variants and forwards clicks + disabled", () => {
    const onClick = vi.fn();
    const { rerender } = render(
      <Button variant="primary" size="sm" onClick={onClick}>
        Go
      </Button>,
    );
    const btn = screen.getByRole("button", { name: "Go" });
    expect(btn.className).toContain("bg-neon");
    fireEvent.click(btn);
    expect(onClick).toHaveBeenCalledTimes(1);
    rerender(
      <Button variant="danger" disabled onClick={onClick}>
        Go
      </Button>,
    );
    const dis = screen.getByRole("button", { name: "Go" });
    expect(dis.getAttribute("disabled")).not.toBeNull();
    fireEvent.click(dis);
    expect(onClick).toHaveBeenCalledTimes(1);
  });
});

describe("TextInput", () => {
  it("labels, hints and reports errors inline", () => {
    const { rerender } = render(<TextInput label="Nombre" hint="ayuda" />);
    expect(screen.getByLabelText("Nombre")).toBeDefined();
    expect(screen.getByText("ayuda")).toBeDefined();
    rerender(<TextInput label="Nombre" error="requerido" />);
    const input = screen.getByLabelText("Nombre");
    expect(input.getAttribute("aria-invalid")).toBe("true");
    expect(screen.getByRole("alert").textContent).toContain("requerido");
  });
});

describe("Check and Toggle", () => {
  it("toggle dispatches boolean changes", async () => {
    const onChange = vi.fn();
    render(<Check checked={false} onChange={onChange} label="C" />);
    fireEvent.click(screen.getByRole("checkbox"));
    await waitFor(() => expect(onChange).toHaveBeenCalledWith(true));
  });

  it("switch reflects controlled state", () => {
    const { container, rerender } = render(<Toggle checked={false} onChange={() => {}} label="T" />);
    expect(screen.getByText("T")).toBeDefined();
    expect(container.querySelector('[data-state="checked"]')).toBeNull();
    rerender(<Toggle checked onChange={() => {}} label="T" />);
    expect(container.querySelector('[data-state="checked"]')).not.toBeNull();
  });
});

describe("Picker", () => {
  it("selects an option from the listbox", async () => {
    // jsdom lacks ResizeObserver/scrollTo, which Ark's Positioner needs —
    // stub them so the listbox machine can settle (same stubs any Ark
    // overlay test needs).
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    );
    if (!Element.prototype.scrollTo) {
      Element.prototype.scrollTo = () => {};
    }
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(
      <Picker
        label="Modo"
        value="a"
        onChange={onChange}
        options={[
          { value: "a", label: "Alpha" },
          { value: "b", label: "Beta" },
        ]}
      />,
    );
    // user-event dispatches the full pointer sequence Ark selects on
    // (fireEvent.click alone never reaches the listbox machine).
    await user.click(screen.getByRole("combobox"));
    await user.click(await screen.findByRole("option", { name: "Beta" }));
    expect(onChange).toHaveBeenCalledWith("b");
  });

  it("shows inline errors", () => {
    render(<Picker label="M" value="a" onChange={() => {}} options={[]} error="mal" />);
    expect(screen.getByRole("alert").textContent).toContain("mal");
  });
});

describe("TabSet", () => {
  const tabs = [
    { id: "one", label: "Uno", content: <p>c1</p> },
    { id: "two", label: "Dos", content: <p>c2</p> },
  ];
  it("switches panels and notifies", async () => {
    const onChange = vi.fn();
    const { rerender } = render(<TabSet tabs={tabs} value="one" onChange={onChange} label="T" />);
    expect(screen.getByText("c1")).toBeDefined();
    fireEvent.click(screen.getByRole("tab", { name: "Dos" }));
    await waitFor(() => expect(onChange).toHaveBeenCalledWith("two"));
    rerender(<TabSet tabs={tabs} value="two" onChange={onChange} label="T" />);
    expect(screen.getByText("c2")).toBeDefined();
  });
});

describe("Modal", () => {
  it("renders nothing closed; traps content open with labelled close", async () => {
    const onOpenChange = vi.fn();
    const { rerender } = render(
      <Modal open={false} onOpenChange={onOpenChange} title="T">
        <p>body</p>
      </Modal>,
    );
    expect(screen.queryByRole("dialog")).toBeNull();
    rerender(
      <Modal open onOpenChange={onOpenChange} title="T" description="D">
        <p>body</p>
      </Modal>,
    );
    expect(await screen.findByRole("dialog")).toBeDefined();
    expect(screen.getByText("body")).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: "Cerrar diálogo" }));
    await waitFor(() => expect(onOpenChange).toHaveBeenCalledWith(false));
  });
});

describe("Meter", () => {
  it("exposes determinate values and honest indeterminate state", () => {
    const { rerender } = render(<Meter value={40} label="Subiendo" />);
    const bar = screen.getByRole("progressbar");
    expect(bar.getAttribute("aria-valuenow")).toBe("40");
    expect(bar.getAttribute("aria-valuemax")).toBe("100");
    rerender(<Meter value={null} label="Trabajando" />);
    expect(screen.getByRole("progressbar")).toBeDefined();
    expect(screen.getByText("…")).toBeDefined();
  });
});
