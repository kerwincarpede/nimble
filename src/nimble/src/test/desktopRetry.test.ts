import { expect, it, vi } from "vitest";

type Failed = { name: string; error: string; screenshot?: string };
type Retry = {
  failedCases: (report: string) => Failed[];
  firstFailure: (screenshot: string) => string;
  mergeReports: (first: string, second: string) => { text: string; flaky: Failed[]; failed: string[] };
  warning: (flaky: { name: string; error: string }) => string;
};

const retry = () => vi.importActual<Retry>("../../scripts/desktop-retry.mjs");

const report = (result: string, rows: string[], rest = "") =>
  [
    `# Desktop tests: ${result}`,
    "",
    "- System: linux",
    "- Commit: abc",
    "",
    "| Case | Result | Seconds | Screenshot |",
    "| --- | --- | --- | --- |",
    ...rows,
  ].join("\n") + `\n${rest}`;

const first = report("fail", [
  "| tiles two windows | pass | 1.2 | [tiles-two-windows.png](tiles-two-windows.png) |",
  "| X11: the bar opens | **fail**: Timed out waiting until the bar shows. a \\| b | 10.4 | [X11-the-bar-opens.png](X11-the-bar-opens.png) |",
  "| leader opens | **fail**: Not finished after 45 seconds. | 45.0 | none |",
  "| leader closes | **fail**: Not run, because an earlier case ran out of time. | 0.0 | none |",
]);

it("lists the cases a desktop report says failed or did not run", async () => {
  const { failedCases } = await retry();

  expect(failedCases(first)).toEqual([
    { name: "X11: the bar opens", error: "Timed out waiting until the bar shows. a \\| b", screenshot: "X11-the-bar-opens.png" },
    { name: "leader opens", error: "Not finished after 45 seconds.", screenshot: undefined },
    { name: "leader closes", error: "Not run, because an earlier case ran out of time.", screenshot: undefined },
  ]);
  expect(failedCases(report("pass", ["| tiles two windows | pass | 1.2 | none |"]))).toEqual([]);
  expect(failedCases("")).toEqual([]);
});

it("reports a case that passes the second time as flaky and passes the run", async () => {
  const { mergeReports, warning } = await retry();
  const second = report("pass", [
    "| X11: the bar opens | pass | 2.0 | [X11-the-bar-opens.png](X11-the-bar-opens.png) |",
    "| leader opens | pass | 3.0 | [leader-opens.png](leader-opens.png) |",
    "| leader closes | pass | 4.0 | [leader-closes.png](leader-closes.png) |",
  ]);

  const joined = mergeReports(first, second);

  expect(joined.failed).toEqual([]);
  expect(joined.flaky.map(({ name }) => name)).toEqual(["X11: the bar opens", "leader opens"]);
  expect(joined.text).toBe(
    report("pass", [
      "| tiles two windows | pass | 1.2 | [tiles-two-windows.png](tiles-two-windows.png) |",
      "| X11: the bar opens | pass on the second run | 2.0 | [X11-the-bar-opens.png](X11-the-bar-opens.png) |",
      "| leader opens | pass on the second run | 3.0 | [leader-opens.png](leader-opens.png) |",
      // It never ran the first time, so it is not flaky.
      "| leader closes | pass | 4.0 | [leader-closes.png](leader-closes.png) |",
      "",
      "## Flaky",
      "",
      "These cases failed, then passed when they ran again, so they did not fail the run.",
      "",
      "| Case | First failure | Screenshot of the failure |",
      "| --- | --- | --- |",
      "| X11: the bar opens | Timed out waiting until the bar shows. a \\| b | [first-failure-X11-the-bar-opens.png](first-failure-X11-the-bar-opens.png) |",
      "| leader opens | Not finished after 45 seconds. | none |",
    ]),
  );
  expect(warning(joined.flaky[0])).toBe(
    "::warning title=Flaky desktop test::X11: the bar opens failed, then passed when it ran again: Timed out waiting until the bar shows. a \\| b",
  );
});

it("fails the run for a case that fails twice and keeps its second failure", async () => {
  const { mergeReports } = await retry();
  const second = report(
    "fail",
    [
      "| X11: the bar opens | **fail**: The bar is 2 px too low. | 9.0 | [X11-the-bar-opens.png](X11-the-bar-opens.png) |",
      "| leader opens | pass | 3.0 | none |",
      "| leader closes | pass | 4.0 | none |",
    ],
    "\nLeft behind:\n\n- Test window 2\n",
  );

  const joined = mergeReports(first, second);

  expect(joined.failed).toEqual(["X11: the bar opens"]);
  expect(joined.flaky.map(({ name }) => name)).toEqual(["leader opens"]);
  expect(joined.text).toMatch(/^# Desktop tests: fail\n/);
  expect(joined.text).toContain("| X11: the bar opens | **fail**: The bar is 2 px too low. | 9.0 |");
  expect(joined.text).toContain("\nOn the second run:\n\nLeft behind:\n\n- Test window 2\n");
});

it("fails every case the second run did not report", async () => {
  const { mergeReports } = await retry();

  const joined = mergeReports(first, "");

  expect(joined.failed).toEqual(["X11: the bar opens", "leader opens", "leader closes"]);
  expect(joined.flaky).toEqual([]);
  expect(joined.text).toBe(first);
});

it("shortens a long failure and escapes percent signs in the warning", async () => {
  const { firstFailure, warning } = await retry();

  const text = warning({ name: "bar", error: `usedPercent 10% ${"x".repeat(400)}` });

  expect(text).toContain("bar failed, then passed when it ran again: usedPercent 10%25 xxx");
  expect(text.endsWith("x...")).toBe(true);
  expect(text.length).toBeLessThan(420);
  expect(firstFailure("bar.png")).toBe("first-failure-bar.png");
});
