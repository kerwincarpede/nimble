import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { guideHidden, guideSteps, noteFocusSeen, setGuideHidden } from "./guideSteps";
import SetupChecklist from "./SetupChecklist";

const row = { name: "Mail", color: null, displays: [], enter: [], leave: [], keys: [], benches: [], commands: [] };

describe("setup guide", () => {
  beforeEach(() => localStorage.clear());

  it("has five steps with keys and a bar and three without, each changing as you go", () => {
    expect(guideSteps([], null, true, false).map((step) => step.done)).toEqual([false, false, false, false, false]);
    const steps = guideSteps([{ ...row, displays: ["D"] }], { shortcuts: { direct: { "Alt+1": "workspace-switch Mail" } } }, true, true);
    expect(steps.map((step) => step.done)).toEqual([true, true, true, true, false]);
    expect(guideSteps([], null, false, false).map((step) => step.title)).toEqual(["Make a Workspace", "Choose its display", "Pick a theme and window focus"]);
  });

  it("opens each step and hides with Not now", async () => {
    const user = userEvent.setup();
    const onOpen = vi.fn();
    const onCreate = vi.fn();
    const onHide = vi.fn();
    render(<SetupChecklist canCreate steps={guideSteps([row], null, true, false)} onOpen={onOpen} onCreate={onCreate} onHide={onHide} />);
    expect(screen.getByText("1 of 5 done")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Show the bar" }));
    expect(onOpen).toHaveBeenLastCalledWith({ kind: "themes" });
    await user.click(screen.getByRole("button", { name: "Pick a theme and window focus" }));
    expect(onOpen).toHaveBeenLastCalledWith({ kind: "themes" });
    expect(guideSteps([row], null, true, false)[4].done).toBe(false);
    noteFocusSeen();
    expect(guideSteps([row], null, true, false)[4].done).toBe(true);
    await user.click(screen.getByRole("button", { name: /Make a Workspace/ }));
    expect(onCreate).toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Hide" }));
    expect(onHide).toHaveBeenCalled();
    setGuideHidden(true);
    expect(guideHidden()).toBe(true);
    setGuideHidden(false);
    expect(guideHidden()).toBe(false);
  });
});
