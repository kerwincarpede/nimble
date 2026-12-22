import { describe, expect, it } from "vitest";
import { setupSteps } from "./steps";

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
