import { describe, expect, it } from "vitest";
import { dated, nearMiss } from "./placeholders";

const now = new Date(2026, 0, 5, 4, 7);
const meant = (text: string) => nearMiss(text)?.meant ?? null;

describe("placeholders", () => {
  it("fills in local dates and the time, every time, and leaves the rest", () => {
    expect(dated("{today} {today:long} {time} {today} {clipboard} {cursor} {Today}", now)).toBe("2026-01-05 5 January 2026 04:07 2026-01-05 {clipboard} {cursor} {Today}");
  });

  it("knows a near miss of each name", () => {
    expect(["{TODAY}", "{date}", "{today's date}", "{tody}", "{toady}"].map(meant)).toEqual(Array(5).fill("{today}"));
    expect(["{long date}", "{today: long}", "{date:long}"].map(meant)).toEqual(Array(3).fill("{today:long}"));
    expect(["{Time}", "{cursor }", "{curser}", "{Clipbord}"].map(meant)).toEqual(["{time}", "{cursor}", "{cursor}", "{clipboard}"]);
    expect(nearMiss("on {today} or {date}")).toEqual({ written: "{date}", meant: "{today}", at: 14 });
  });

  it("leaves names that work, and code, alone", () => {
    expect(["{today} {today:long} {time} {cursor} {clipboard}", "${date}", "{{ date }}", "{{date}}", "{% time %}", "{name}", "{ timer }", "{id}", "{}", "{ return today }", "\\{date}"].map(meant)).toEqual(Array(11).fill(null));
  });
});
