import { act, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { mockCommands } from "../test/mockCommands";
import { unavailableTargets } from "../runtime/types";
import type { GlassRect } from "../bar/glass";
import { DEFAULT_MENU_SETTINGS } from "./menuSettings";
import Overlay from "./Overlay";
import type { HelpMode, MenuItem } from "./types";

const items = (count: number): MenuItem[] => Array.from({ length: count }, (_, at) => ({ type: "action", key: `F${at + 1}`, action: { id: `a${at}`, label: `App ${at}`, targets: unavailableTargets() } }));

/** Gives each element a size of its own, so a rect says what it is behind. */
const WIDTHS: [string, number][] = [[".ov-panel", 400], [".ov-column", 180], [".ov-wells i", 170], [".ov-prompt", 90]];

function menu(props: { skin: string; nativeGlass?: boolean; count?: number; helpMode?: HelpMode; seeThrough?: number }) {
  const calls = mockCommands({ leader_request: () => null, bar_glass_update: () => null });
  const view = render(
    <Overlay
      leader={{ id: "main", name: "Main", trigger: { key: "Tab", mode: "tap", holdMs: 300 }, helpMode: props.helpMode ?? "always", helpDelayMs: 9e6, items: items(props.count ?? 10) }}
      platform="macos"
      settings={{ ...DEFAULT_MENU_SETTINGS, seeThrough: props.seeThrough ?? 40 }}
      look={{ theme: { skin: props.skin } }}
      nativeGlass={props.nativeGlass ?? true}
    />,
  );
  act(() => { vi.advanceTimersByTime(50); });
  const updates = () => calls.filter(({ cmd }) => cmd === "bar_glass_update").map(({ payload }) => (payload as { rects: GlassRect[] }).rects);
  return { ...view, updates, behind: () => updates()[updates().length - 1]?.map(({ width }) => width) };
}

describe("the menu's glass", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      return new DOMRect(0, 0, WIDTHS.find(([selector]) => this.matches(selector))?.[1] ?? 0, 100);
    });
  });
  afterEach(() => {
    vi.restoreAllMocks();
    vi.useRealTimers();
  });

  it("goes behind the panel, or behind Orchid's islands alone", () => {
    expect(menu({ skin: "monolith" }).behind()).toEqual([400]);
    expect(menu({ skin: "orchid" }).behind()).toEqual([180, 180]);
    expect(menu({ skin: "orchid", count: 30 }).behind()).toEqual([170, 170]);
  });

  it("goes behind the prompt alone while hidden keys wait", () => {
    expect(menu({ skin: "monolith", helpMode: "delayed" }).behind()).toEqual([90]);
  });

  it("is cleared when the menu goes", () => {
    const { unmount, updates, behind } = menu({ skin: "ember" });
    expect(behind()).toEqual([400]);
    unmount();
    expect(updates()[updates().length - 1]).toEqual([]);
  });

  it("goes before the panel has faded out", async () => {
    const { container, behind } = menu({ skin: "monolith" });
    const panel = container.querySelector<HTMLElement>(".ov-panel")!;
    const fadeTo = (opacity: number) => act(async () => {
      panel.style.opacity = String(opacity);
      await Promise.resolve();
      vi.advanceTimersByTime(20);
    });
    await fadeTo(0.45);
    expect(behind()).toEqual([400]);
    await fadeTo(0.2);
    expect(behind()).toEqual([]);
  });

  it("is in place before the menu's first frame", () => {
    vi.stubGlobal("requestAnimationFrame", () => 1);
    try {
      expect(menu({ skin: "monolith" }).behind()).toEqual([400]);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("asks for nothing away from macOS, or when the menu is solid", () => {
    expect(menu({ skin: "monolith", nativeGlass: false }).updates()).toEqual([]);
    expect(menu({ skin: "monolith", seeThrough: 0 }).updates()).toEqual([]);
  });
});
