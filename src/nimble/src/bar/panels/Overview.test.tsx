import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import type { BarOverviewWorkspace } from "../api";
import { Overview } from "./Overview";

const workspace = (name: string, showing = false): BarOverviewWorkspace => ({ name, showing, windows: 1, chord: null, layout: "tiles" });

it("moves up and down between the lines a display's cards are drawn on", async () => {
  const user = userEvent.setup();
  const names = ["One", "Two", "Three", "Four", "Five"];
  render(<Overview displayId="local" onSwitch={() => {}} onLayout={() => {}} data={{ displays: [
    { id: "local", name: "Built-in", workspaces: names.map((name) => workspace(name, name === "One")) },
    { id: "other", name: "Studio", workspaces: [workspace("Six"), workspace("Seven")] },
  ] }} />);
  const card = (name: string) => screen.getByRole("button", { name });
  expect(card("One")).toHaveFocus();
  await user.keyboard("{ArrowDown}");
  expect(card("Four")).toHaveFocus();
  await user.keyboard("{ArrowDown}");
  expect(card("Six")).toHaveFocus();
  await user.keyboard("{ArrowUp}");
  expect(card("Four")).toHaveFocus();
  await user.keyboard("{ArrowUp}");
  expect(card("One")).toHaveFocus();
  await user.keyboard("{ArrowRight}{ArrowRight}{ArrowDown}");
  expect(card("Five")).toHaveFocus();
  await user.keyboard("{ArrowLeft}{ArrowLeft}");
  expect(card("Three")).toHaveFocus();
  await user.keyboard("{ArrowRight}");
  expect(card("Four")).toHaveFocus();
});
