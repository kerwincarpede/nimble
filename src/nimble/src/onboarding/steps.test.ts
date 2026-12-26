import { describe, expect, it } from "vitest";
import { setupSteps, skipWorkspacesNote } from "./steps";

it("says what skipping the Workspaces step keeps when there are some already", () => {
  expect(skipWorkspacesNote(true, false)).toBe("Skipping makes 4 numbered Workspaces and shows the Workspace bar.");
  expect(skipWorkspacesNote(true, false, 2)).toBe("Skipping keeps your Workspaces and shows the Workspace bar.");
  expect(skipWorkspacesNote(false, false, 2)).toBe("Skipping keeps your Workspaces.");
});

describe("setupSteps", () => {
  it("asks for Workspaces only when Nimble tiles windows", () => {
    expect(setupSteps(false, true)).toEqual(["windows", "style", "workspaces", "apps", "statistics", "done"]);
    expect(setupSteps(false, false)).toEqual(["windows", "style", "apps", "statistics", "done"]);
    expect(setupSteps(false, null)).toEqual(["windows", "style", "apps", "statistics", "done"]);
  });

  it("has three steps where Nimble can’t move windows", () => {
    expect(setupSteps(true, null)).toEqual(["apps", "statistics", "done"]);
  });
});
