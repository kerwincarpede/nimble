import { afterEach, describe, expect, it } from "vitest";
import { setLocale } from "../test/locale";
import { nextCheckText, resetAtText } from "../bar/ai-usage/format";
import { number, seconds, time } from "./format";

describe("seconds", () => {
  it("shows tenths for whole tenths and hundredths otherwise", () => {
    expect(seconds(300)).toBe("0.3 s");
    expect(seconds(2000)).toBe("2.0 s");
    expect(seconds(250)).toBe("0.25 s");
    expect(seconds(0)).toBe("0.0 s");
  });

  it("uses the system's decimal mark", () => {
    setLocale("de-DE");
    expect(seconds(300)).toBe("0,3 s");
    expect(seconds(250)).toBe("0,25 s");
  });
});

describe("a Mac whose region differs from its language", () => {
  afterEach(() => { delete window.nimbleRegion; });
  const afternoon = new Date(2026, 11, 2, 15, 0);

  it("writes times and numbers as its region does", () => {
    expect(time(afternoon)).toBe("3:00 PM");
    window.nimbleRegion = { twelveHour: false, decimal: ",", group: "." };
    expect(time(afternoon)).toBe("15:00");
    expect(time(new Date(2026, 11, 2, 0, 5))).toBe("00:05");
    expect(nextCheckText(afternoon.getTime() / 1000)).toBe("Next check at 15:00.");
    expect(resetAtText(afternoon.getTime() / 1000, afternoon)).toBe("15:00");
    expect(seconds(250)).toBe("0,25 s");
    expect(number(1234.5)).toBe("1.234,5");
  });

  it("keeps a 12-hour clock for a language that writes 24 hours", () => {
    setLocale("de-DE");
    window.nimbleRegion = { twelveHour: true, decimal: ".", group: "," };
    expect(time(afternoon)).toMatch(/^0?3:00 PM$/);
    expect(seconds(250)).toBe("0.25 s");
  });
});
