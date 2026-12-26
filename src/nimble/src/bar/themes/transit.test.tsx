import { cleanup, render, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { applyCss } from "../../test/css";
import type { BarShape, BarState, LayoutNotice } from "../api";
import { BarFace } from "../BarFace";
import { NetworkReadings } from "../network/NetworkWidget";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import { SampleReadings } from "../SampleReadings";
import { WIDGET_SAMPLES } from "../widgets";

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

  describe("on a bar with a size", () => {
    const FIGURE = ".bar-system-value, .bar-reading-ring + span";
    let width = 1512;
    const seen = (part: Element) => getComputedStyle(part).visibility !== "hidden";
    const widthOf = (part: HTMLElement): number => {
      if (part.matches(".bar-preset-surface")) return width;
      if (part.matches(".bar-preset-start, .bar-preset-end")) return width / 2 - 120;
      if (part.matches(".bar-preset-workspaces")) return 44 * part.childElementCount;
      if (part.matches(".bar-device-date")) return 80;
      if (part.matches(FIGURE)) return 30;
      if (part.matches(".bar-cap")) return 34 * part.childElementCount + [...part.querySelectorAll<HTMLElement>(`${FIGURE}, .bar-device-date`)].filter(seen).reduce((sum, value) => sum + widthOf(value), 0);
      return 32;
    };
    beforeEach(() => {
      width = 1512;
      removeCss = applyCss(...CSS);
      vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function get(this: HTMLElement) { return widthOf(this); });
      vi.spyOn(HTMLElement.prototype, "offsetLeft", "get").mockImplementation(function get(this: HTMLElement) {
        if (!this.closest(".bar-preset-end")) return 10;
        const caps = [...this.parentElement!.children] as HTMLElement[];
        return width - 8 - caps.slice(caps.indexOf(this)).reduce((sum, cap) => sum + widthOf(cap) + 10, -10);
      });
      vi.spyOn(Element.prototype, "scrollWidth", "get").mockImplementation(function get(this: Element) {
        return this.parentElement?.matches(".bar-notice-label") ? 0 : 150;
      });
      vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function get(this: Element) {
        const half = (this as HTMLElement).dataset.half;
        return half === "left" ? new DOMRect(width / 2 - 234, 0, 132, 40) : half === "right" ? new DOMRect(width / 2 + 102, 0, 88, 40) : new DOMRect(0, 0, 0, 0);
      });
    });
    afterEach(() => vi.restoreAllMocks());

    const scene = (state: BarState, failure?: string) => <SampleReadings><BarFace state={state} failure={failure} /></SampleReadings>;
    const shown = (bar: HTMLElement) => [/^CPU/, /^Memory/, /^Battery/, /^Volume/].filter((name) => seen(within(bar).getByRole("button", { name }).querySelector(".bar-reading-ring + span")!)).map(String);
    const dated = (bar: HTMLElement) => seen(bar.querySelector(".bar-device-date")!);

    it("gives up the date before any figure, and never brings it back as the bar narrows", () => {
      const looks = [1512, 1100, 900, 800].map((size) => {
        width = size;
        const bar = draw(transit("top", { notch: 32 }));
        const look = [dated(bar), shown(bar).length];
        cleanup();
        return look;
      });
      expect(looks).toEqual([[true, 4], [false, 4], [false, 0], [false, 0]]);
    });

    it("shows memory's percentage with the others on a narrow display", () => {
      const state = transit("top", { notch: 32 });
      expect(shown(draw({ ...state, display: { ...state.display, narrow: true } }))).toHaveLength(4);
    });

    it("keeps a low battery's figure when the others have gone", () => {
      width = 900;
      const state = transit("top", { notch: 32 });
      const view = render(scene(state));
      const bar = view.container.querySelector("main")!;
      within(bar).getByRole("button", { name: /^Battery/ }).dataset.power = "low";
      view.rerender(scene({ ...state, revision: 2 }));
      expect(shown(bar)).toEqual([String(/^Battery/)]);
      expect(dated(bar)).toBe(false);
    });

    it("fits the readings again when one arrives late", async () => {
      width = 1200;
      const state = transit("top", { notch: 32, extra: ["network"] });
      const late = (value: typeof WIDGET_SAMPLES.network) => <SampleReadings><NetworkReadings value={value}><BarFace state={state} /></NetworkReadings></SampleReadings>;
      const view = render(late({ ...WIDGET_SAMPLES.network, connection: null }));
      const bar = view.container.querySelector("main")!;
      expect(dated(bar)).toBe(true);
      view.rerender(late(WIDGET_SAMPLES.network));
      await waitFor(() => expect(dated(bar)).toBe(false));
    });

    it("shows a whole failure where it fits, and as much as fits where it does not", () => {
      const look = (size: number, extra: BarShape["end"] = []) => {
        width = size;
        const bar = draw(transit("top", { notch: 32, extra }), "Window management is off.");
        expect(within(bar).getByRole("alert")).toHaveTextContent("Window management is off.");
        const { alert } = bar.dataset;
        cleanup();
        return alert;
      };
      expect(look(1512)).toBe("words");
      expect(look(860, ["network", "bluetooth"])).toBe("lines");
    });

    it("moves a notice to the other side of the camera when the readings leave it no room", () => {
      const notice = { previous: "tiles", layout: "tiles", zoneLayoutName: null, cycle: [], style: "bar", stayMs: 1, sent: { window: 9, app: "Browser", workspace: "Plan" } } as LayoutNotice;
      const leans = (size: number) => {
        width = size;
        const { container } = render(<SampleReadings><BarFace state={transit("top", { notch: 32 })} notice={{ shown: notice, open: true }} /></SampleReadings>);
        const { lean } = container.querySelector("main")!.dataset;
        cleanup();
        return lean;
      };
      expect(leans(1512)).toBeUndefined();
      expect(leans(1100)).toBe("left");
    });

    it("leaves no trace of the fit when the theme changes", () => {
      width = 800;
      const state = transit("top", { notch: 32 });
      const view = render(scene(state));
      const other = { ...state, display: { ...state.display, preset: { ...state.display.preset!, skin: "tide" as const } } };
      expect(view.container.querySelector("[data-gave]")).not.toBeNull();
      view.rerender(scene(other));
      expect(view.container.querySelector("[data-gave]")).toBeNull();
      expect(view.container.innerHTML).not.toContain("--transit-");
    });
  });

  it.each(["left", "right"] as const)("puts AM on its own line in the %s edge's clock", (side) => {
    removeCss = applyCss(...CSS);
    const minutes = draw(transit(side)).querySelector(".bar-device-stack > span:last-child")!;
    expect(getComputedStyle(minutes).whiteSpace).toBe("normal");
    expect(getComputedStyle(minutes).width).toBe("min-content");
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
