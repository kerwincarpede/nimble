import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { unavailableTargets } from "../runtime/types";
import { changeMenu, closeMenu, leaveMs, leavingFor, openMenu, opening, revealHelp, rowDelay, shake } from "./menuMotion";
import { panelSpot } from "./menuPlace";
import { DEFAULT_MENU_SETTINGS, menuDress } from "./menuSettings";
import { legendOf } from "./pairs";

type Call = [Keyframe[], KeyframeAnimationOptions];

function panelWith(top = 100) {
  const panel = document.createElement("div");
  panel.innerHTML = `<div class="ov-rim"></div><div class="ov-crumbs"></div><div class="ov-keys">
    <div class="ov-column"><i class="ov-tile pressed"></i><i class="ov-tile"></i></div><div class="ov-column"><i class="ov-tile"></i></div></div>`;
  Object.defineProperty(panel, "offsetTop", { value: top });
  return panel;
}

describe("menu motion", () => {
  const animate = vi.fn<(...call: Call) => { playState: string; cancel: () => void }>(() => ({ playState: "running", cancel: () => {} }));
  const timings = () => animate.mock.calls.map(([, { duration, delay }]) => [duration, delay]);
  beforeEach(() => {
    animate.mockClear();
    Object.defineProperty(HTMLElement.prototype, "animate", { value: animate, configurable: true, writable: true });
  });
  afterEach(() => void Reflect.deleteProperty(HTMLElement.prototype, "animate"));

  it("brings rows in across both columns, 10 ms apart and never later than 56 ms", () => {
    expect([0, 1, 5, 6, 16].map(rowDelay)).toEqual([0, 10, 50, 56, 56]);
    openMenu(panelWith(), "monolith", "lively", "center", undefined, false, true);
    expect(timings()).toEqual([[172, 0], [172, 0], [160, 40], [132, 0], [132, 10], [132, 0]]);
  });

  it("moves in from the side it opens on", () => {
    expect(opening("ember", "left").from).toBe("translateX(-9px)");
    expect(opening("ember", "right").from).toBe("translateX(9px)");
    expect(opening("overdrive", "pointer", 0.8).from).toBe("translateX(6px)");
    expect(opening("overdrive", "pointer", 0.2).from).toBe("translateX(-6px)");
  });

  it("reveals help without moving the panel", () => {
    revealHelp(panelWith(), "halo", "lively");
    expect(animate.mock.calls[1][0]).toEqual([{ opacity: 0.45 }, { opacity: 1 }]);
  });

  it("resizes one surface for 140 ms as a submenu's keys slide in", () => {
    const from = { left: "0px", top: "0px", width: "254px", height: "224px" };
    changeMenu(panelWith(), "orchid", "lively", from, true);
    expect(animate.mock.calls[0][0][0]).toMatchObject(from);
    expect(timings()).toEqual([[140, 0], [166, 0], [166, 0]]);
    expect(animate.mock.calls[1][0][0]).toMatchObject({ transform: "translateX(12px)" });
  });

  it("rises toward the notch for a Bench, and only as far as the window allows", () => {
    closeMenu(panelWith(300), "monolith", "lively", "handoff");
    closeMenu(panelWith(12), "monolith", "lively", "handoff");
    const ends = animate.mock.calls.map(([frames]) => frames[frames.length - 1].transform).filter(Boolean);
    expect(ends).toEqual(["translateY(-40px) scale(.94)", "translateY(-12px) scale(.94)"]);
    expect(leaveMs("monolith", "lively", "handoff")).toBe(180);
    expect(leaveMs("overdrive", "lively", "handoff")).toBe(138);
    expect(leaveMs("monolith", "lively", "close")).toBe(122);
  });

  it("only fades when calm, and plays nothing when off", () => {
    openMenu(panelWith(), "monolith", "calm", "center", undefined, false, true);
    closeMenu(panelWith(), "monolith", "calm", "fire");
    expect(animate.mock.calls.every(([frames]) => frames.every((frame) => Object.keys(frame).join() === "opacity"))).toBe(true);
    expect(timings().every(([duration]) => duration === 90)).toBe(true);
    animate.mockClear();
    openMenu(panelWith(), "monolith", "off", "center", undefined, false, true);
    shake(document.createElement("i"), "off");
    closeMenu(panelWith(), "monolith", "off", "close");
    expect(animate).not.toHaveBeenCalled();
    expect(leaveMs("monolith", "off", "fire")).toBe(0);
  });

  it("hands off only to a Bench run the notch will show", () => {
    const bench = { key: "b", label: "Desk", profileId: "desk" };
    expect(leavingFor({ type: "workspace", mode: "switch", ...bench })).toBe("handoff");
    expect(leavingFor({ type: "workspace", mode: "activate", ...bench })).toBe("handoff");
    expect(leavingFor({ type: "workspace", mode: "restore", ...bench })).toBe("fire");
    expect(leavingFor({ type: "action", key: "a", action: { id: "a", label: "A", targets: unavailableTargets() } })).toBe("fire");
    expect(leavingFor(undefined)).toBe("fire");
  });
});

describe("menu place", () => {
  const canvas = { width: 424, height: 480 };
  const size = { width: 254, height: 224 };
  it("keeps the chosen corner, edge or centre still whatever the panel's size", () => {
    expect(panelSpot(canvas, size, "center", null)).toMatchObject({ left: 85, top: 128, origin: "50% 50%" });
    expect(panelSpot(canvas, size, "topLeft", null)).toMatchObject({ left: 24, top: 24 });
    const right = panelSpot(canvas, size, "bottomRight", null);
    expect([right.left + size.width, right.top + size.height, right.above]).toEqual([400, 456, true]);
  });
  it("opens round the pointer, inside the window", () => {
    expect(panelSpot(canvas, size, "pointer", [0.5, 0.5])).toMatchObject({ left: 85, top: 128, origin: "127px 112px" });
    expect(panelSpot(canvas, size, "pointer", [0, 1])).toMatchObject({ left: 8, top: 248 });
  });
});

describe("menu look", () => {
  it("takes See-through and Roundness from the theme until they are changed", () => {
    const ember = { theme: { skin: "ember" } };
    const monolith = menuDress(null, DEFAULT_MENU_SETTINGS);
    const themed = menuDress(ember, DEFAULT_MENU_SETTINGS);
    expect(themed.theme.id).toBe("ember");
    expect(themed.roundness).toBe(themed.theme.panel.radius);
    expect(monolith.theme.id).toBe("monolith");
    expect(menuDress(ember, { ...DEFAULT_MENU_SETTINGS, seeThrough: 60, roundness: 4 })).toMatchObject({ alpha: 0.4, roundness: 4 });
  });

  it("writes macOS symbols and Windows words in fixed-width columns", () => {
    expect(legendOf("a", "macos").className).toBeUndefined();
    expect(legendOf("Enter", "macos")).toEqual({ text: "↩", className: "ov-symbol" });
    expect(legendOf("Enter", "windows")).toEqual({ text: "Enter", className: "ov-wide" });
    expect(legendOf("PageUp", "linux").className).toBe("ov-wide");
    expect(legendOf("F12", "linux").className).toBe("ov-three");
  });
});
