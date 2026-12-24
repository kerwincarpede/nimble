import { cleanup, render, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { applyCss } from "../../test/css";
import type { BarShape, BarState } from "../api";
import { BarFace } from "../BarFace";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import { SampleReadings } from "../SampleReadings";

const CSS = ["src/bar/bar.css", "src/bar/themes/themes.css", "src/bar/themes/transit.css"];
let removeCss = () => undefined as void;

afterEach(() => {
  cleanup();
  removeCss();
  removeCss = () => undefined;
});

type Row = BarState["workspaces"]["rows"][number];

const row = (name: string, extra: Partial<Row> = {}): Row => ({ name, displayId: "local", showing: false, windows: 1, ...extra });

const ROWS = [
  row("Code"), row("Design", { showing: true }), row("Lobby", { windows: 0 }), row("4"),
  row("Video", { displayId: "studio", showing: true }),
];

function transit(side: BarShape["side"], { notch = 0, rows = ROWS, managing = true, extra = [] as BarShape["end"] } = {}): BarState {
  const vertical = side === "left" || side === "right";
  const shape: BarShape = {
    side, length: "full", align: "centre", finish: "plain", thickness: vertical ? 48 : 40, margin: 1, radius: 0,
    start: ["frontApp", "ai"], centre: ["workspaces"], end: ["cpu", "memory", ...extra, "battery", "volume", "clock"],
  };
  return {
    revision: 1, platform: "macos", panel: null,
    frontApp: { pid: 7, name: "Ghostty", bundleId: "com.mitchellh.ghostty", icon: null },
    display: {
      id: "local", notchWidth: notch ? 185 : 0, notchHeight: notch, notchOffset: 0, narrow: false, shape,
      layout: vertical ? (side === "left" ? "rail-left" : "rail-right") : side === "bottom" ? "bottom" : "capsules",
      widgets: [...shape.start, ...shape.centre, ...shape.end].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset({ ...DEFAULT_PRESET, cur: "pill", curFill: "accent", effects: "slide" }), skin: "transit" },
    },
    workspaces: { managing, rows },
  };
}

function draw(state: BarState, failure?: string) {
  const { container } = render(<SampleReadings><BarFace state={state} failure={failure} /></SampleReadings>);
  return container.querySelector<HTMLElement>("main")!;
}

const stations = (nav: HTMLElement) => within(nav).getAllByRole("button");

function rulesFor(element: Element, pseudo: "::before" | "::after" | "") {
  return [...document.styleSheets].flatMap((sheet) => [...sheet.cssRules])
    .filter((rule): rule is CSSStyleRule => "selectorText" in rule && (rule as CSSStyleRule).selectorText.includes('data-skin="transit"'))
    .filter(({ selectorText }) => pseudo ? selectorText.includes(pseudo) : !selectorText.includes("::"))
    .filter((rule) => element.matches(rule.selectorText.split(pseudo || "::").join("")))
    .map((rule) => rule.cssText);
}

const joined = (station: Element) => {
  const rules = rulesFor(station, "::before");
  return rules.some((rule) => rule.includes("var(--transit-line)")) && !rules.some((rule) => /content: none/.test(rule));
};

describe("Transit", () => {
  it("fills the current stop in full on the first frame of a switch", () => {
    removeCss = applyCss(...CSS);
    const current = within(draw(transit("top"))).getByRole("button", { name: "Workspace Design" });
    const motions = [...document.styleSheets].flatMap((sheet) => [...sheet.cssRules])
      .filter((rule): rule is CSSStyleRule => "selectorText" in rule && !/(?<!:not\()\[data-intro\]/.test((rule as CSSStyleRule).selectorText))
      .filter(({ selectorText }) => selectorText.includes('data-skin="transit"') && selectorText.includes("::after") && current.matches(selectorText.split("::after").join("")))
      .flatMap(({ style }) => [style.animation, style.transition])
      .filter((motion) => motion && motion !== "none");
    expect(motions.filter((motion) => !/^transform [^,]*(\([^)]*\))?$/.test(motion))).toEqual([]);
  });

  it.each(["top", "bottom", "left", "right"] as const)("numbers every station on the %s edge, with a picture or the name's first letter", (side) => {
    const nav = within(draw(transit(side))).getByRole("navigation", { name: "Workspaces" });
    const faces = stations(nav).map((station) => ({
      picture: station.querySelector("[data-glyph]")?.getAttribute("data-glyph") ?? null,
      text: station.textContent.replace(/^.*windows?/, ""),
    }));
    expect(faces).toEqual([
      { picture: "code", text: "1" }, { picture: "design", text: "2" }, { picture: null, text: "L3" }, { picture: null, text: "4" }, { picture: "video", text: "5" },
    ]);
  });

  it.each(["top", "left"] as const)("starts its line at the first station on the %s edge and joins every one after it", (side) => {
    removeCss = applyCss(...CSS);
    const nav = within(draw(transit(side))).getByRole("navigation", { name: "Workspaces" });
    expect(stations(nav).map(joined)).toEqual([false, true, true, true, true]);
  });

  it("starts a new line on each side of a camera, so neither runs into it", () => {
    removeCss = applyCss(...CSS);
    const bar = within(draw(transit("top", { notch: 32 })));
    const lines = ["Workspaces, left of the camera", "Workspaces, right of the camera"].map((name) => stations(bar.getByRole("navigation", { name })).map(joined));
    expect(lines).toEqual([[false, true, true], [false, true]]);
  });

  it("fills only the current station with the accent, and outlines the clock", () => {
    removeCss = applyCss(...CSS);
    const bar = draw(transit("top"));
    const nav = within(bar).getByRole("navigation", { name: "Workspaces" });
    const filled = stations(nav).filter((station) => rulesFor(station, "::after").some((rule) => /background: var\(--bar-accent\)/.test(rule)));
    expect(filled).toEqual([within(nav).getByRole("button", { current: true })]);
    const time = rulesFor(within(bar).getByRole("button", { name: /^Clock/ }).lastElementChild!, "").join("\n");
    expect(time).toMatch(/border: [^;]*var\(--bar-accent\)/);
    expect(time).not.toMatch(/background[^;]*var\(--bar-accent\)/);
  });

  it("tells occupied, empty and elsewhere stations apart by their ring", () => {
    removeCss = applyCss(...CSS);
    const nav = within(within(draw(transit("top"))).getByRole("navigation", { name: "Workspaces" }));
    const rings = [/Code/, /Lobby/, /Video/].map((name) => rulesFor(nav.getByRole("button", { name }), "::after").join());
    expect(new Set(rings).size).toBe(3);
  });

  it("keeps a low battery's figure after every other figure and the date have gone", () => {
    removeCss = applyCss(...CSS);
    const bar = draw(transit("top", { notch: 32 }));
    const room = (name: RegExp) => getComputedStyle(within(bar).getByRole("button", { name })).getPropertyValue("--transit-show");
    const battery = within(bar).getByRole("button", { name: /^Battery/ });
    expect(new Set([room(/^CPU/), room(/^Memory/), room(/^Battery/), room(/^Volume/)])).toEqual(new Set(["var(--transit-figure)"]));
    battery.dataset.power = "low";
    expect(room(/^Battery/)).toBe("var(--transit-low-figure)");
    expect(room(/^CPU/)).toBe("var(--transit-figure)");
    within(bar).getByRole("button", { name: /^CPU/ }).dataset.level = "critical";
    expect(room(/^CPU/)).toBe("var(--transit-hot-figure)");
  });

  it("sets aside room for a failure, so the figures give way to it", () => {
    removeCss = applyCss(...CSS);
    const kept = (failure?: string) => {
      const bar = draw(transit("top", { notch: 32, extra: ["network", "bluetooth"] }), failure);
      const room = getComputedStyle(bar.querySelector(".bar-preset-end")!).getPropertyValue("--transit-pill");
      cleanup();
      return room;
    };
    expect(kept()).toBe("");
    expect(kept("Window management is off.")).toBe("190px");
  });

  it("keeps the readings at the far edge when no station sits past the camera", () => {
    removeCss = applyCss(...CSS);
    const end = (rows: Row[]) => {
      const bar = draw(transit("top", { notch: 32, rows }));
      const place = getComputedStyle(bar.querySelector(".bar-preset-end")!).justifyContent;
      cleanup();
      return place;
    };
    expect(end([row("Code", { showing: true })])).toBe("flex-end");
    expect(end(ROWS)).not.toBe("flex-end");
  });

  it.each(["left", "right"] as const)("puts a failure where the front app was on the %s edge, so no station moves under the pointer", (side) => {
    removeCss = applyCss(...CSS);
    const well = draw(transit(side));
    expect(getComputedStyle(well.querySelector(".bar-front-app")!).visibility).toBe("visible");
    cleanup();
    const failed = draw(transit(side), "Window management is off.");
    const alert = within(failed).getByRole("alert");
    expect(alert).toHaveTextContent("Window management is off.");
    expect(getComputedStyle(alert.parentElement!).position).toBe("absolute");
    expect(getComputedStyle(failed.querySelector(".bar-front-app")!).visibility).toBe("hidden");
  });

  it("stops every station and line from moving under Reduce motion", async () => {
    const { readFileSync } = await import("node:fs");
    const styles = readFileSync("src/bar/themes/transit.css", "utf8");
    const reduced = [...styles.matchAll(/@media \(prefers-reduced-motion: reduce\) \{([\s\S]*?)\n\}/g)].map(([, rules]) => rules).join("\n");
    expect(reduced).toMatch(/\.bar-workspace[^{]*\{[^}]*animation: none/);
    expect(reduced).toMatch(/transition: none/);
  });
});
