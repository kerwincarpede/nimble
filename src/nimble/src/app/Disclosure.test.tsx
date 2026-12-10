import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import Disclosure from "./Disclosure";

describe("Disclosure", () => {
  it("opens and closes from its title and shows its summary beside it", async () => {
    const user = userEvent.setup();
    render(<Disclosure title="Advanced" summary="3 set"><p>Hidden fields</p></Disclosure>);
    const title = screen.getByText("Advanced");
    expect(title.closest("summary")).toHaveTextContent("Advanced3 set");
    expect(title.closest("details")).not.toHaveAttribute("open");
    await user.click(title);
    expect(title.closest("details")).toHaveAttribute("open");
    expect(screen.getByText("Hidden fields")).toBeVisible();
    await user.click(title);
    expect(title.closest("details")).not.toHaveAttribute("open");
  });

  it("starts open when asked", () => {
    render(<Disclosure title="More positions" open><p>Thirds</p></Disclosure>);
    expect(screen.getByText("More positions").closest("details")).toHaveAttribute("open");
  });
});
