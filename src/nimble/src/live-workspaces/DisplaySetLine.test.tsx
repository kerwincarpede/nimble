import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import DisplaySetLine from "./DisplaySetLine";
import { displaySetName } from "./displaySets";
import type { DisplaySet } from "./api";

const office: DisplaySet = {
  id: "1+S",
  name: "Office",
  displays: [{ id: "1", name: "Built-in" }, { id: "S", name: "Studio Display" }],
  bench: "Desk",
};

describe("DisplaySetLine", () => {
  it("names the set and offers Rename, Forget and a Bench to run when it connects", async () => {
    const onChange = vi.fn();
    render(<DisplaySetLine set={office} benches={["Desk", "Studio"]} onChange={onChange} />);
    expect(screen.getByText("Office")).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "When these displays connect" })).toHaveTextContent("Run Desk");

    await userEvent.click(screen.getByRole("button", { name: "Forget" }));
    expect(onChange).toHaveBeenLastCalledWith({ forget: true });

    await userEvent.click(screen.getByRole("button", { name: "Rename" }));
    const field = screen.getByRole("textbox", { name: "Name these displays" });
    await userEvent.clear(field);
    await userEvent.type(field, "Studio desk{Enter}");
    expect(onChange).toHaveBeenLastCalledWith({ name: "Studio desk" });
  });

  it("chooses a Bench to run when the set connects", async () => {
    const onChange = vi.fn();
    render(<DisplaySetLine set={{ ...office, bench: undefined }} benches={["Desk"]} onChange={onChange} />);
    await userEvent.click(screen.getByRole("combobox", { name: "When these displays connect" }));
    await userEvent.click(screen.getByRole("option", { name: /Run Desk/ }));
    expect(onChange).toHaveBeenLastCalledWith({ bench: "Desk" });
  });

  it("names an unnamed set by its displays", () => {
    expect(displaySetName({ ...office, name: undefined })).toBe("Built-in and Studio Display");
  });
});
