import { useState } from "react";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import PreferredDisplays from "./PreferredDisplays";

const workArea = { x: 0, y: 0, width: 1000, height: 800 };
const laptop = { id: "L", name: "Laptop", primary: true, builtIn: true, workArea };
const right = { id: "R", name: "Right", primary: false, workArea };
const known = [{ id: "L", name: "Laptop" }, { id: "R", name: "Right" }, { id: "S", name: "Samsung" }];

function Journey({ start }: { start: string[] }) {
  const [value, setValue] = useState(start);
  return <PreferredDisplays value={value} displays={[laptop, right]} known={known} onlyWhenConnected={false} onOnlyWhenConnected={() => {}} onChange={setValue} />;
}
const items = () => within(screen.getByRole("group", { name: "Preferred displays" })).getAllByRole("listitem");

describe("PreferredDisplays", () => {
  it("adds displays in order, including one that isn't connected, and says which is in use", async () => {
    const user = userEvent.setup();
    render(<Journey start={[]} />);
    expect(screen.getByText("Main display, whichever that is.")).toBeVisible();
    const add = async (name: RegExp) => {
      await user.click(screen.getByRole("combobox", { name: "Add preferred display" }));
      await user.click(screen.getByRole("option", { name }));
    };
    await add(/^Samsung, Not connected/);
    await add(/^Right/);
    expect(items()[0]).toHaveTextContent("Samsung Not connected");
    expect(items()[1]).toHaveTextContent("Right In use");
    await add(/^Main display, Whichever is main/);
    await add(/^Laptop, Main now/);
    expect(items().map((item) => item.textContent)).toEqual(["Samsung Not connected", "Right In use", "Laptop", "Main display"]);
    expect(screen.getByRole("button", { name: "Move Laptop down" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Move Main display up" })).toBeDisabled();
    expect(screen.queryByRole("combobox", { name: "Add preferred display" })).not.toBeInTheDocument();
  });

  it("can prefer only the main display, whichever that is", async () => {
    const user = userEvent.setup();
    render(<Journey start={["main"]} />);
    expect(items().map((item) => item.textContent)).toEqual(["Main display In use"]);
    expect(screen.queryByText(/Uses the first one/)).not.toBeInTheDocument();
    await user.click(screen.getByRole("combobox", { name: "Add preferred display" }));
    expect(screen.getByRole("option", { name: /^Laptop/ })).toBeVisible();
    expect(screen.queryByRole("option", { name: /^Main display/ })).not.toBeInTheDocument();
  });

  it("reorders and removes displays, keeping focus on the list", async () => {
    const user = userEvent.setup();
    render(<Journey start={["Samsung", "Right", "built-in"]} />);
    await user.click(screen.getByRole("button", { name: "Move Laptop up" }));
    expect(items().map((item) => item.textContent)).toEqual(["Samsung Not connected", "Laptop In use", "Right"]);
    await waitFor(() => expect(screen.getByRole("button", { name: "Move Laptop up" })).toHaveFocus());
    await user.click(screen.getByRole("button", { name: "Remove Laptop" }));
    expect(items().map((item) => item.textContent)).toEqual(["Samsung Not connected", "Right In use"]);
    await waitFor(() => expect(screen.getByRole("button", { name: "Remove Right" })).toHaveFocus());
  });
});
