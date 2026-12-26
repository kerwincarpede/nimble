import { expect, it } from "vitest";
import { LATE_WHEEL_MS, WHEEL_STEP_PX, limitSlots, missedNotch, sameSlot, steppedWorkspace, wheelSteps, workspaceSlots } from "./workspaces";

const row = (name: string, displayId: string, label: string) =>
  ({ name, displayId, showing: false, windows: 1, label });

it("shows each Workspace by its label across displays", () => {
  const external = [row("Web", "external", "3"), row("Chat", "external", "4")];
  expect(workspaceSlots(external, "external").map((slot) => slot.number)).toEqual(["3", "4"]);
  const builtIn = [row("Mail", "built-in", "1"), row("Code", "built-in", "2")];
  expect(workspaceSlots(builtIn, "built-in").map((slot) => slot.number)).toEqual(["1", "2"]);
  expect(workspaceSlots([row("Terminal", "external", "T")], "external")[0].number).toBe("T");
});

it("treats a slot as the same until its Workspace or its place on the display changes", () => {
  const rows = [row("Web", "external", "3"), row("Chat", "external", "4")];
  const [web, chat] = workspaceSlots(rows, "external");
  expect(sameSlot(web, workspaceSlots(rows, "external")[0])).toBe(true);
  expect(sameSlot(web, chat)).toBe(false);
  expect(sameSlot(web, workspaceSlots([{ ...rows[0] }], "external")[0])).toBe(false);
  expect(sameSlot(web, { ...web, number: "9" })).toBe(false);
  expect(sameSlot(web, { ...web, current: true })).toBe(false);
  expect(sameSlot(web, { ...web, showingElsewhere: true })).toBe(false);
});

it("keeps the current Workspace and those showing elsewhere when only a few can be drawn", () => {
  const rows = ["1", "2", "3", "4", "5"].map((label) => ({ ...row(label, label === "4" ? "external" : "built-in", label), showing: label === "4" || label === "5" }));
  const shown = (most?: number) => limitSlots(workspaceSlots(rows, "built-in"), most).map((slot) => slot.number);
  expect(shown()).toEqual(["1", "2", "3", "4", "5"]);
  expect(shown(4)).toEqual(["1", "4", "5"]);
  expect(shown(2)).toEqual(["5"]);
});

it("steps once per wheel notch, or per distance of smooth scrolling, and starts over on a turn or a rest", () => {
  const travel = { travelled: 0, at: 0 };
  expect(wheelSteps(travel, { deltaX: 0, deltaY: 120, deltaMode: 0 }, 1000)).toBe(1);
  expect(wheelSteps(travel, { deltaX: 0, deltaY: -3, deltaMode: 1 }, 1010)).toBe(-1);
  const half = WHEEL_STEP_PX / 2;
  expect(wheelSteps(travel, { deltaX: half, deltaY: 0, deltaMode: 0 }, 1020)).toBe(0);
  expect(wheelSteps(travel, { deltaX: half + 1, deltaY: 0, deltaMode: 0 }, 1030)).toBe(1);
  expect(wheelSteps(travel, { deltaX: -half, deltaY: 0, deltaMode: 0 }, 1040)).toBe(0);
  expect(wheelSteps(travel, { deltaX: -half, deltaY: 0, deltaMode: 0 }, 2000)).toBe(0);
  expect(wheelSteps(travel, { deltaX: 0, deltaY: 0, deltaMode: 0 }, 2010)).toBe(0);
});

it("steps once per notch of a clicking wheel, however little macOS moves for it", () => {
  const travel = { travelled: 0, at: 0 };
  const steps = [40, 40, 4, -40, 0].map((deltaY, index) => wheelSteps(travel, { deltaX: 0, deltaY, deltaMode: 0 }, 1000 + index * 500, true));
  expect(steps).toEqual([1, 1, 1, -1, 0]);
});

it("counts a notch that came just before macOS said the wheel clicks, once", () => {
  const travel = { travelled: 0, at: 0 };
  wheelSteps(travel, { deltaX: 0, deltaY: -4, deltaMode: 0 }, 1000);
  expect(missedNotch(travel, 1010)).toBe(-1);
  expect(missedNotch(travel, 1011)).toBe(0);
  wheelSteps(travel, { deltaX: 0, deltaY: 40, deltaMode: 0 }, 2000);
  expect(missedNotch(travel, 2001 + LATE_WHEEL_MS)).toBe(0);
});

it("steps from the current Workspace among the slots given and stops at the ends", () => {
  const rows = ["1", "2", "3"].map((name, index) => ({ name, displayId: "local", showing: index === 1, windows: 1 }));
  const slots = workspaceSlots(rows, "local");
  expect(steppedWorkspace(slots, 1)).toBe("3");
  expect(steppedWorkspace(slots, -5)).toBe("1");
  expect(steppedWorkspace(slots, 0)).toBeNull();
  expect(steppedWorkspace([], 1)).toBeNull();
  const last = workspaceSlots(rows.map((row, index) => ({ ...row, showing: index === 2 })), "local");
  expect(steppedWorkspace(last, 1)).toBeNull();
});
