import { expect, it } from "vitest";
import { sameSlot, workspaceSlots } from "./workspaces";

const row = (name: string, displayId: string, position: number) =>
  ({ name, displayId, focused: false, showing: false, windows: 1, position });

it("labels named Workspaces by their configured position across displays", () => {
  const external = [row("Web", "external", 3), row("Chat", "external", 4)];
  expect(workspaceSlots(external, "external").map((slot) => slot.number)).toEqual(["3", "4"]);
  const builtIn = [row("Mail", "built-in", 1), row("Code", "built-in", 2)];
  expect(workspaceSlots(builtIn, "built-in").map((slot) => slot.number)).toEqual(["1", "2"]);
  expect(workspaceSlots([row("7", "external", 3)], "external")[0].number).toBe("7");
});

it("treats a slot as the same until its Workspace or its place on the display changes", () => {
  const rows = [row("Web", "external", 3), row("Chat", "external", 4)];
  const [web, chat] = workspaceSlots(rows, "external");
  expect(sameSlot(web, workspaceSlots(rows, "external")[0])).toBe(true);
  expect(sameSlot(web, chat)).toBe(false);
  expect(sameSlot(web, workspaceSlots([{ ...rows[0] }], "external")[0])).toBe(false);
  expect(sameSlot(web, { ...web, number: "9" })).toBe(false);
  expect(sameSlot(web, { ...web, current: true })).toBe(false);
  expect(sameSlot(web, { ...web, showingElsewhere: true })).toBe(false);
});
