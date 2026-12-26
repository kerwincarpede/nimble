import { afterEach, describe, expect, it, vi } from "vitest";
import { crowded, hideWidgets, showWidgets } from "./widgetRoom";

const zone = (name: string, from: number, to: number) => ({ zone: name, from, to });
const DISPLAY = { from: 0, to: 1000 };

afterEach(() => { vi.restoreAllMocks(); });

describe("crowded", () => {
  it("accepts parts that only touch", () => {
    expect(crowded([zone("start", 0, 100), zone("end", 101, 1000)], DISPLAY, { from: 400, to: 600 })).toEqual(new Set(["end"]));
    expect(crowded([zone("start", 0, 400), zone("end", 600, 1001)], DISPLAY, { from: 400, to: 600 })).toEqual(new Set());
  });

  it("names both sides of an overlap and the side that leaves the bar", () => {
    expect(crowded([zone("end", 300, 500), zone("start", 0, 325)], DISPLAY, null)).toEqual(new Set(["start", "end"]));
    expect(crowded([zone("start", 0, 325), zone("end", 900, 1045)], DISPLAY, null)).toEqual(new Set(["end"]));
  });
});

const WIDTHS: Record<string, number> = { "bar-front-app": 60, "bar-workspace": 100, "bar-teams": 40, "bar-github": 40, "bar-system-cpu": 60, "bar-device-clock": 80 };

function bar(width: number) {
  const main = document.createElement("main");
  main.innerHTML = `<div class="bar-preset-surface">
    <div class="bar-preset-zone" id="start"><div class="bar-cap"><i class="bar-front-app"></i></div><nav class="bar-cap bar-preset-workspaces"><i class="bar-workspace"></i></nav></div>
    <div class="bar-preset-zone" id="end"><div class="bar-cap"><i class="bar-teams"></i><i class="bar-github"></i></div><div class="bar-cap"><i class="bar-system-cpu"></i><i class="bar-device-clock"></i></div></div>
  </div>`;
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    if (!this.matches("i")) return { left: 0, right: width } as DOMRect;
    const hidden = (element: Element) => {
      const gone = element.closest<HTMLElement>(".bar-preset-zone")?.dataset.without?.split(" ") ?? [];
      return gone.some((name) => element.matches(`.bar-${name}, .bar-system-${name}`) || (name === "frontApp" && element.matches(".bar-front-app")));
    };
    let left = 0;
    for (const piece of main.querySelectorAll("i")) {
      const size = hidden(piece) ? 0 : WIDTHS[piece.className];
      if (piece === this) return { left, right: left + size } as DOMRect;
      left += size;
    }
    return { left: 0, right: 0 } as DOMRect;
  });
  const without = (id: string) => main.querySelector<HTMLElement>(`#${id}`)!.dataset.without;
  return { main, without };
}

describe("hideWidgets", () => {
  it("leaves a bar that fits alone", () => {
    const { main, without } = bar(380);
    hideWidgets(main, () => {});
    expect([without("start"), without("end")]).toEqual([undefined, undefined]);
  });

  it("hides whole widgets, least useful first, until the clock is inside the bar", () => {
    const { main, without } = bar(300);
    hideWidgets(main, () => {});
    expect([without("start"), without("end")]).toEqual([undefined, "teams github"]);
    expect(main.querySelector("#end > .bar-cap")).toHaveAttribute("data-spent");
    showWidgets(main);
    expect(without("end")).toBeUndefined();
    expect(main.querySelector("[data-spent]")).toBeNull();
  });

  it("hides nothing when fitting again from the crowded state makes room", () => {
    const { main, without } = bar(300);
    hideWidgets(main, () => { main.querySelector("#end > .bar-cap")!.remove(); });
    expect([without("start"), without("end")]).toEqual([undefined, undefined]);
  });
});
