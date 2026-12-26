import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { applyCss } from "../../test/css";
import { afterNextFrame } from "../../test/frames";
import type { BarShape, BarState, LayoutNotice } from "../api";
import { AiUsagePanel } from "../ai-usage/AiUsagePanel";
import { limit, provider, usage } from "../ai-usage/fixtures";
import { BarFace } from "../BarFace";
import { DEFAULT_PRESET, storedPreset } from "../preset";
import { AiUsagePanelContext } from "../readings";
import { SampleReadings } from "../SampleReadings";
import { NetworkReadings } from "../network/NetworkWidget";
import { WIDGET_SAMPLES } from "../widgets";

const READINGS = ["cpu", "memory", "battery", "volume", "clock"];
const NAMES = ["Code", "Design", "Plan", "Chat"];

function folio(side: BarShape["side"], { notch = 0, names = NAMES, managing = true }: { notch?: number; names?: string[]; managing?: boolean } = {}): BarState {
  const vertical = side === "left" || side === "right";
  const shape: BarShape = {
    side, length: "full", align: "centre", finish: "plain", thickness: vertical ? 40 : 28, margin: 0, radius: 0,
    start: ["frontApp"], centre: ["workspaces"], end: READINGS,
  };
  return {
    revision: 1, platform: "macos", panel: null,
    frontApp: { pid: 7, name: "Ghostty", bundleId: "com.mitchellh.ghostty", icon: null },
    display: {
      id: "local", notchWidth: notch ? 185 : 0, notchHeight: notch, notchOffset: 0, narrow: false, shape,
      layout: vertical ? (side === "left" ? "rail-left" : "rail-right") : side === "bottom" ? "bottom" : "capsules",
      widgets: [...shape.start, ...shape.centre, ...shape.end].map((id) => ({ id, enabled: true })),
      preset: { ...storedPreset({ ...DEFAULT_PRESET, cur: "pill", curFill: "accent", effects: "quiet", dividers: false }), skin: "folio" },
    },
    workspaces: {
      managing,
      rows: names.map((name, index) => ({
        name, label: String(index + 1), displayId: "local", showing: index === 1, windows: name === "Chat" ? 0 : 1,
      })),
    },
  };
}

const draw = (state: BarState, failure?: string) => render(<SampleReadings><BarFace state={state} failure={failure} /></SampleReadings>).container.querySelector("main")!;
const faces = (nav: HTMLElement) => within(nav).getAllByRole("button").map((slot) => [...slot.querySelectorAll(".bar-slot-number, .bar-slot-name")].map((part) => part.textContent).join(" "));
const shown = (element: Element | null) => element !== null && getComputedStyle(element).display !== "none";

let removeCss: () => void;
beforeEach(() => { removeCss = applyCss("src/bar/bar.css", "src/bar/themes/themes.css", "src/bar/themes/folio.css"); });
afterEach(() => { cleanup(); removeCss(); });

describe("Folio", () => {
  it("prints the ink tab in full on the first frame of a switch", () => {
    const current = within(draw(folio("top"))).getByRole("button", { name: "Workspace Design" });
    const { animation, transition } = getComputedStyle(current);
    expect([animation, transition].filter((motion) => motion && motion !== "none")).toEqual([]);
  });

  it.each(["top", "bottom"] as const)("names every Workspace beside its number on the %s edge", (side) => {
    const nav = within(draw(folio(side))).getByRole("navigation", { name: "Workspaces" });
    const slots = within(nav).getAllByRole("button");
    expect(faces(nav)).toEqual(["1 Code", "2 Design", "3 Plan", "4 Chat"]);
    for (const [index, slot] of slots.entries()) expect(shown(within(slot).getByText(NAMES[index]))).toBe(true);
  });

  it.each(["left", "right"] as const)("shows numbers alone on the %s rail, with the name still spoken", (side) => {
    const nav = within(draw(folio(side))).getByRole("navigation", { name: "Workspaces" });
    expect(within(nav).queryByText("Design")).toBeNull();
    for (const number of ["1", "2", "3", "4"]) expect(within(nav).getByText(number)).toBeInTheDocument();
    expect(within(nav).getByRole("button", { name: /Design/, current: true })).toBeInTheDocument();
  });

  it("prints only the current Workspace on the ink tab", () => {
    const nav = within(draw(folio("top"))).getByRole("navigation", { name: "Workspaces" });
    const inked = within(nav).getAllByRole("button").filter((slot) => {
      const style = getComputedStyle(slot);
      return (style.background || style.backgroundColor).includes("var(--bar-accent)");
    });
    expect(inked).toEqual([within(nav).getByRole("button", { current: true })]);
  });

  it("keeps a long name whole in its tooltip", () => {
    const long = "Quarterly planning and budget review";
    const slot = within(draw(folio("top", { names: ["Code", long] }))).getByRole("button", { current: true });
    expect(slot.title).toContain(long);
    expect(getComputedStyle(within(slot).getByText(long)).textOverflow).toBe("ellipsis");
  });

  it("splits the Workspaces either side of a camera", () => {
    const bar = draw(folio("top", { notch: 32 }));
    const half = (name: string) => faces(within(bar).getByRole("navigation", { name }));
    expect([...half("Workspaces, left of the camera"), ...half("Workspaces, right of the camera")]).toEqual(["1 Code", "2 Design", "3 Plan", "4 Chat"]);
  });

  describe("beside a camera", () => {
    const NAME = 40;
    let zone = 0;
    beforeEach(() => {
      vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function width(this: HTMLElement) {
        if (this.matches(".bar-preset-start, .bar-preset-end")) return zone;
        if (this.matches(".bar-cap")) return 60;
        return this.matches(".bar-device-date") ? 50 : 10;
      });
      vi.spyOn(Element.prototype, "scrollWidth", "get").mockReturnValue(NAME);
    });
    afterEach(() => vi.restoreAllMocks());

    const visible = (bar: HTMLElement) => within(bar).getAllByRole("button", { name: /^Workspace/ })
      .filter((slot) => getComputedStyle(slot.querySelector(".bar-slot-name")!).visibility !== "hidden")
      .map((slot) => slot.querySelector(".bar-slot-name")!.textContent);

    it("names every Workspace while there is room", () => {
      zone = 900;
      expect(visible(draw(folio("top", { notch: 32 })))).toEqual(NAMES);
    });

    it("names only the current Workspace when there is not", () => {
      zone = 90;
      expect(visible(draw(folio("top", { notch: 32 })))).toEqual(["Design"]);
    });

    it("fits the names beside a reading again when it arrives late, and leaves the other half's alone", async () => {
      vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function width(this: HTMLElement) {
        if (this.matches(".bar-preset-start, .bar-preset-end")) return 440;
        if (this.matches(".bar-cap")) return this.querySelector(".bar-network") ? 220 : 60;
        return this.matches(".bar-device-date") ? 50 : 10;
      });
      const state = folio("top", { notch: 32 });
      state.display.shape!.end = ["network", ...READINGS];
      state.display.widgets.push({ id: "network", enabled: true });
      const late = (value: typeof WIDGET_SAMPLES.network) => <SampleReadings><NetworkReadings value={value}><BarFace state={state} /></NetworkReadings></SampleReadings>;
      const view = render(late({ ...WIDGET_SAMPLES.network, connection: null }));
      const bar = view.container.querySelector("main")!;
      expect(visible(bar)).toEqual(NAMES);
      view.rerender(late(WIDGET_SAMPLES.network));
      await afterNextFrame();
      expect(visible(bar)).toEqual(["Code", "Design"]);
    });

    it("leaves no trace of the fit when the theme changes", () => {
      zone = 90;
      const state = folio("top", { notch: 32 });
      const view = render(<SampleReadings><BarFace state={state} /></SampleReadings>);
      const other = { ...state, display: { ...state.display, preset: { ...state.display.preset!, skin: "tide" as const } } };
      view.rerender(<SampleReadings><BarFace state={other} /></SampleReadings>);
      const bar = view.container.querySelector("main")!;
      expect(bar.querySelector("[data-names], [data-dropped], [data-least]")).toBeNull();
      expect(bar.style.getPropertyValue("--folio-lead")).toBe("");
    });
  });

  const PIECES = ".bar-workspace, .bar-cap:not(.bar-preset-workspaces) > *";

  describe("when the readings run short of room", () => {
    const FAILURE = "Window management is off.";
    const rect = (left: number, width: number, top = 0, height = 28) => ({ left, right: left + width, top, bottom: top + height, width, height, x: left, y: top }) as DOMRect;
    const figures = (bar: HTMLElement) => ["cpu", "memory", "battery", "volume"].filter((kind) => {
      const figure = bar.querySelector(`.bar-system-${kind} .bar-system-value, .bar-device-${kind} > span`);
      return figure !== null && getComputedStyle(figure).visibility !== "hidden";
    });
    afterEach(() => vi.restoreAllMocks());

    const roomy = () => vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function width(this: HTMLElement) {
      return this.matches(".bar-preset-surface, .bar-preset-zone") ? 1500 : 10;
    });

    function measureMessage(room: number) {
      roomy();
      vi.spyOn(Element.prototype, "scrollWidth", "get").mockImplementation(function width(this: Element) {
        return this.matches(".bar-error-text") ? 160 : 10;
      });
      vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(room);
    }

    it("lets every percentage give way to a failure that would be cut", () => {
      measureMessage(80);
      expect(figures(draw(folio("top"), FAILURE))).toEqual([]);
    });

    it("keeps the percentages beside a failure that fits", () => {
      measureMessage(200);
      expect(figures(draw(folio("top"), FAILURE))).toEqual(["cpu", "memory", "battery", "volume"]);
    });

    it("shows memory's percentage with the others on a narrow display", () => {
      const state = folio("top");
      expect(figures(draw({ ...state, display: { ...state.display, narrow: true } }))).toEqual(["cpu", "memory", "battery", "volume"]);
    });

    it.each([[640, []], [900, ["cpu", "memory", "battery", "volume"]]])("clears the way for a notice beside the camera when the readings start at %i", (start, left) => {
      roomy();
      vi.spyOn(Element.prototype, "scrollWidth", "get").mockReturnValue(140);
      vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function box(this: Element) {
        if (this.matches("main")) return rect(0, 1000);
        if (this.matches(PIECES)) return rect(0, 0);
        return this.matches(".bar-preset-end .bar-cap") ? rect(start, 60) : rect(0, 60);
      });
      const notice: LayoutNotice = { previous: "tiles", layout: "tiles", zoneLayoutName: null, cycle: [], style: "bar", stayMs: 2000, sent: { window: 9, app: "Browser", workspace: "Plan" } };
      const bar = render(<SampleReadings><BarFace state={folio("top", { notch: 32 })} notice={{ shown: notice, open: true }} /></SampleReadings>).container.querySelector("main")!;
      expect(figures(bar)).toEqual(left);
    });

    it.each([[500, ["cpu", "memory", "battery", "volume"]], [300, []]])("drops the percentages down a side only when the readings reach the Workspaces, at %i", (start, left) => {
      vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function box(this: Element) {
        if (this.matches(PIECES)) return rect(0, 0, 0, 0);
        return this.matches(".bar-preset-end") ? rect(0, 40, start, 400) : rect(0, 40, 0, 400);
      });
      expect(figures(draw(folio("left")))).toEqual(left);
    });
  });

  it("gives a failure the date's place, so the Workspaces do not move under the pointer", () => {
    const calm = draw(folio("top"));
    expect(shown(calm.querySelector(".bar-device-date"))).toBe(true);
    cleanup();
    const failed = draw(folio("top"), "Window management is off.");
    expect(within(failed).getByRole("alert")).toHaveTextContent("Window management is off.");
    expect(shown(failed.querySelector(".bar-device-date"))).toBe(false);
    expect(within(failed).getByRole("button", { name: /^Clock/ })).toBeInTheDocument();
  });

  it("says when windows are not managed instead of drawing tabs", () => {
    draw(folio("top", { managing: false }));
    expect(screen.queryByRole("button", { name: /Design/ })).toBeNull();
    expect(screen.getByRole("navigation", { name: "Workspaces" })).not.toBeEmptyDOMElement();
  });

  it("says which AI limit is closest to running out, not only how far behind it is", () => {
    const spent = limit({ name: "Weekly", remaining: 7, tone: "bad", behind: 30, pace: 37 });
    const providers = [
      provider(),
      provider({ id: "codex", name: "Codex", limits: [spent], warning: { limit: "Weekly", behind: 30, runsOutAt: null } }),
    ];
    render(
      <div className="workspace-bar bar-preset" data-skin="folio">
        <AiUsagePanelContext value={usage({ providers })}><AiUsagePanel /></AiUsagePanelContext>
      </div>,
    );
    const closest = within(screen.getByRole("region", { name: "Closest to its limit" }));
    expect(closest.getByText(/Codex · Weekly/)).toBeInTheDocument();
    expect(closest.getByText(/^7%/)).toBeInTheDocument();
    expect(closest.getByText("30% behind pace")).toBeInTheDocument();
  });
});
