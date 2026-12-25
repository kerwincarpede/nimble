import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import type { KeyLayout } from "../runtime/types";
import KeyboardView from "./KeyboardView";
import { planStyle } from "./keyStyles";

const layout: KeyLayout = { labels: {}, missing: [], modifierTypes: false, question: null, gnome: false, places: {}, recorded: {} };

it("has a tab for each set of modifiers and moves between them with the arrow keys", async () => {
  const user = userEvent.setup();
  const plan = planStyle({ style: "nimble", modifier: "Alt" }, { platform: "windows", layout, portal: false, workspaces: ["1", "2"], leaderKeys: [] });
  render(<KeyboardView plan={plan} modifier="Alt" platform="windows" layout={layout} />);
  const tabs = screen.getAllByRole("tab");
  expect(tabs.length).toBeGreaterThan(1);
  expect(tabs[0]).toHaveAttribute("aria-selected", "true");
  const before = screen.getAllByRole("button").length;
  expect(before).toBeGreaterThan(0);
  await user.click(tabs[0]);
  await user.keyboard("{ArrowRight}");
  expect(screen.getAllByRole("tab")[1]).toHaveAttribute("aria-selected", "true");
  expect(screen.getAllByRole("tab")[1]).toHaveFocus();
  await user.keyboard("{End}");
  const last = screen.getAllByRole("tab").length - 1;
  expect(screen.getAllByRole("tab")[last]).toHaveFocus();
  await user.keyboard("{Home}");
  expect(screen.getAllByRole("tab")[0]).toHaveFocus();
});
