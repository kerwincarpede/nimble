import { describe, expect, it } from "vitest";
import { choiceWidth, markerAt, miniClip, noticeLayouts, noticeMiddle, noticeShape, noticeTiming, noticeWords, type NoticeSpace } from "./layoutNotice";

const notched: NoticeSpace = { cameraWidth: 180, cameraHeight: 32, centre: { width: 374, bottom: 32, numbers: 374 }, black: true, corner: 12, flare: 10 };
const flat: NoticeSpace = { cameraWidth: 0, cameraHeight: 0, centre: { width: 180, bottom: 32, numbers: 180 }, black: true, corner: 12, flare: 10 };

describe("layout notice shape", () => {
  it("keeps every layout in one row, narrower where the bar has less room", () => {
    expect(choiceWidth(7, 1512)).toBe(100);
    expect(choiceWidth(4, 540)).toBe(100);
    expect(7 * choiceWidth(7, 540)).toBeLessThanOrEqual(500);
    expect(choiceWidth(7, 0)).toBe(100);
    expect([0, 2, 6].map(markerAt)).toEqual(["translateX(0%)", "translateX(200%)", "translateX(600%)"]);
  });

  it("offers the layouts in the cycle, and one left out of it only while it is the layout", () => {
    expect(noticeLayouts({ layout: "tiles", cycle: ["zones", "tiles"] })).toEqual(["tiles", "zones"]);
    expect(noticeLayouts({ layout: "float", cycle: ["zones", "tiles"] })).toEqual(["tiles", "zones", "float"]);
  });

  it("hangs under a black extension that is wide enough to hold it", () => {
    expect(noticeShape("drop", 136, notched)).toMatchObject({ join: "hang", top: 32, width: 136, height: 36 });
    expect(noticeShape("all", 324, notched)).toMatchObject({ join: "hang", top: 32, width: 324, height: 62 });
  });

  it("grows as one shape from the screen edge when it is wider than the extension", () => {
    expect(noticeShape("all", 324, flat)).toEqual({
      join: "slab", top: 0, width: 324, height: 94, corner: 18, flare: 10, bodyTop: 32,
      from: { width: 180, height: 32, corner: 12, flare: 10 },
    });
    expect(noticeShape("drop", 152, flat)).toMatchObject({ join: "slab", top: 0, width: 180 });
  });

  it("starts with the extension's own flares, and with none when there is no extension", () => {
    expect(noticeShape("bar", 330, flat).from.flare).toBe(10);
    expect(noticeShape("all", 324, { ...flat, black: false }).from.flare).toBe(0);
    expect(noticeShape("all", 324, { ...flat, centre: null }).from.flare).toBe(0);
  });

  it("joins the extension when its rounded corners leave too little room to hang", () => {
    const snug = { ...notched, centre: { width: 366, bottom: 32, numbers: 366 } };
    expect(noticeShape("all", 324, snug).join).toBe("hang");
    expect(noticeShape("all", 324, { ...snug, corner: 22 })).toMatchObject({ join: "slab", width: 366 });
  });

  it("comes straight out of the camera between numbers on glass", () => {
    const glass = { ...notched, black: false };
    expect(noticeShape("drop", 136, glass)).toMatchObject({ join: "stem", top: 0, width: 196, from: { width: 180, height: 32 } });
    expect(noticeShape("all", 324, glass)).toMatchObject({ join: "slab", width: 374 });
  });

  it("drops from the bare camera or screen edge when no numbers are in the centre", () => {
    expect(noticeShape("drop", 136, { ...notched, centre: null })).toMatchObject({ join: "slab", top: 0, width: 196, height: 68 });
    expect(noticeShape("drop", 136, { ...flat, centre: null })).toMatchObject({ top: 0, width: 136, height: 36, bodyTop: 0 });
  });

  it("covers every number when it shows in the bar", () => {
    expect(noticeShape("bar", 330, notched)).toMatchObject({ join: "row", width: 374, height: 32 });
    expect(noticeShape("bar", 140, { ...flat, centre: null })).toMatchObject({ width: 140, height: 32 });
  });
});

it("keeps a notice wider than the Workspaces it hangs from on the display", () => {
  expect(noticeMiddle(92, 325, 1920)).toBe(162.5);
  expect(noticeMiddle(1900, 325, 1920)).toBe(1757.5);
  expect(noticeMiddle(960, 325, 1920)).toBe(960);
  expect(noticeMiddle(92, 400, 300)).toBe(150);
});

it("squares a notice off under a bar without corners", () => {
  expect(noticeShape("all", 300, { cameraWidth: 0, cameraHeight: 0, centre: { width: 1920, bottom: 30, numbers: 184 }, black: true, corner: 0, flare: 0 }).corner).toBe(0);
});

it("draws each tiny window on its 32 by 21 display, with the right one in Scrolling running off it", () => {
  expect(miniClip("tiles", 0)).toBe("inset(0px 17px 0px 0px round var(--notice-pane-r, 2.5px))");
  expect(miniClip("accordion", 2)).toBe("inset(0px 10px 0px 0px round var(--notice-pane-r, 2.5px))");
  expect(miniClip("accordion", 2, true)).toBe("inset(-1.5px 8.5px -1.5px -1.5px round var(--notice-pane-r, 4px))");
  expect(miniClip("scrolling", 0)).toBe("inset(0px 5px 0px 5px round var(--notice-pane-r, 2.5px))");
  expect(miniClip("scrolling", 0, true)).toBe("inset(-1.5px 3.5px -1.5px 3.5px round var(--notice-pane-r, 4px))");
  expect(miniClip("scrolling", 1)).toBe("inset(0px -18.5px 0px 28.5px round var(--notice-pane-r, 2.5px))");
  expect(miniClip("scrolling", 2)).toBe(miniClip("accordion", 2));
  expect(miniClip("zones", 2)).toBe("inset(2px 2px 2px 24.4px round var(--notice-pane-r, 1.2px))");
});

it("follows the bar's speed", () => {
  expect(noticeTiming(1.5)).toEqual({ open: 281, close: 210 });
  expect(noticeTiming(1).open).toBeLessThan(noticeTiming(1.5).open);
});

it("counts the part of a long app name that an ellipsis hides", () => {
  const card = document.createElement("div");
  card.innerHTML = '<span class="bar-notice-label"><span>Visual Studio Code</span><small>went to Research</small></span>';
  const label = card.querySelector<HTMLElement>("span")!;
  const size = (part: Element, shown: number, whole: number) => {
    Object.defineProperty(part, "clientWidth", { value: shown });
    Object.defineProperty(part, "scrollWidth", { value: whole });
  };
  size(label, 220, 220);
  size(label.children[0], 112, 176);
  size(label.children[1], 108, 108);
  expect(noticeWords(label)).toBe(221);
  card.dataset.sent = "";
  expect(noticeWords(label)).toBe(285);
});
