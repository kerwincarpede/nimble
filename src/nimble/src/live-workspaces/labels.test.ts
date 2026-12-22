import { expect, it } from "vitest";
import { labelProblem, validLabel, workspaceLabels } from "./labels";

it("skips numbers other Workspaces use", () => {
  const labels = (...rows: [string, string?][]) => workspaceLabels(rows.map(([name, label]) => ({ name, label })));
  expect(labels(["Code"], ["Mail"], ["Web"])).toEqual(["1", "2", "3"]);
  expect(labels(["Code", "2"], ["Mail"], ["Web"])).toEqual(["2", "4", "3"]);
  expect(labels(["Code", "T"], ["7"], ["Web"])).toEqual(["T", "7", "3"]);
  expect(labels(["3"], ["Mail"], ["Web"])).toEqual(["3", "2", "4"]);
  expect(labels(["7", "S"], ["Mail"])).toEqual(["S", "2"]);
});

it("accepts one letter or digit that no other Workspace uses", () => {
  expect([" t ", "É", "5", "ß", "ab", "!", ""].map(validLabel)).toEqual(["T", "É", "5", null, null, null, null]);
  const rows = [{ name: "Code", label: "T" }, { name: "5" }];
  expect(labelProblem("t", rows)).toBe("Code already uses T. Choose another label.");
  expect(labelProblem("5", rows)).toBe("5 already uses 5. Choose another label.");
  expect(labelProblem("t", rows, "Code")).toBeNull();
  expect(labelProblem("", rows)).toBeNull();
});
