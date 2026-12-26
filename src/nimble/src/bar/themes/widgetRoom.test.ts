import { afterEach, describe, expect, it, vi } from "vitest";
import { crowded, fitWidgets, forgetWidgets } from "./widgetRoom";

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

function bar(room: number, sizes = WIDTHS) {
  const main = document.createElement("main");
  main.innerHTML = `<div class="bar-preset-surface">
    <div class="bar-preset-zone" id="start"><div class="bar-cap"><i class="bar-front-app"></i></div><nav class="bar-cap bar-preset-workspaces"><i class="bar-workspace"></i></nav></div>
    <div class="bar-preset-zone" id="end"><div class="bar-cap"><i class="bar-teams"></i><i class="bar-github"></i></div><div class="bar-cap"><i class="bar-system-cpu bar-system-reading">23%</i><i class="bar-device-clock"></i></div></div>
  </div>`;
  const shown = { room, sizes: { ...sizes } };
  const width = (piece: Element) => {
    const gone = piece.closest<HTMLElement>(".bar-preset-zone")!.dataset.without?.split(" ") ?? [];
    const hidden = gone.some((name) => piece.matches(`.bar-${name}, .bar-system-${name}`) || (name === "frontApp" && piece.matches(".bar-front-app")));
    return hidden ? 0 : shown.sizes[piece.classList[0]];
  };
  const measured = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
    if (!this.matches("i")) return { left: 0, right: shown.room } as DOMRect;
    const pieces = [...main.querySelectorAll("i")];
    const left = pieces.slice(0, pieces.indexOf(this as HTMLElement)).reduce((sum, piece) => sum + width(piece), 0);
    return { left, right: left + width(this) } as DOMRect;
  });
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function (this: HTMLElement) {
    return this.matches("i") ? width(this) : shown.room;
  });
  const without = (id: string) => main.querySelector<HTMLElement>(`#${id}`)!.dataset.without;
  return { main, without, shown, measured };
}

describe("fitWidgets", () => {
  it("leaves a bar that fits alone", () => {
    const { main, without } = bar(380);
    fitWidgets(main, () => {});
    expect([without("start"), without("end")]).toEqual([undefined, undefined]);
  });

  it("hides whole widgets, least useful first, until the clock is inside the bar", () => {
    const { main, without } = bar(300);
    fitWidgets(main, () => {});
    expect([without("start"), without("end")]).toEqual([undefined, "teams github"]);
    expect(main.querySelector("#end > .bar-cap")).toHaveAttribute("data-spent");
    forgetWidgets(main);
    expect(without("end")).toBeUndefined();
    expect(main.querySelector("[data-spent]")).toBeNull();
  });

  it("hides nothing when fitting again from the crowded state makes room", () => {
    const { main, without } = bar(300);
    fitWidgets(main, () => { if (main.querySelector(".bar-teams")) main.querySelector("#end > .bar-cap")!.remove(); });
    expect([without("start"), without("end")]).toEqual([undefined, undefined]);
  });

  it("does not measure a crowded bar again until something that takes room changes", () => {
    const { main, without, measured } = bar(300);
    const refit = vi.fn();
    fitWidgets(main, refit);
    measured.mockClear();
    refit.mockClear();
    main.querySelector(".bar-system-cpu")!.textContent = "31%";
    fitWidgets(main, refit);
    fitWidgets(main, refit);
    expect(measured).not.toHaveBeenCalled();
    expect(refit).not.toHaveBeenCalled();
    main.querySelector(".bar-system-cpu")!.textContent = "100%";
    fitWidgets(main, refit);
    expect(refit).toHaveBeenCalled();
    expect(without("end")).toBe("teams github");
  });

  it("starts from the widgets it hid last time instead of hiding them one by one again", () => {
    const { main, without, shown, measured } = bar(240);
    fitWidgets(main, () => {});
    expect(without("end")).toBe("teams github cpu");
    const first = measured.mock.calls.length;
    measured.mockClear();
    shown.room = 241;
    fitWidgets(main, () => {});
    expect(without("end")).toBe("teams github cpu");
    expect(measured.mock.calls.length).toBeLessThan(first);
  });

  it("hides more when a reading grows, and gives widgets back when there is room", () => {
    const { main, without, shown } = bar(345);
    fitWidgets(main, () => {});
    expect(without("end")).toBe("teams");
    shown.sizes["bar-system-cpu"] = 70;
    fitWidgets(main, () => {});
    expect(without("end")).toBe("teams github");
    shown.room = 352;
    fitWidgets(main, () => {});
    expect(without("end")).toBe("teams");
    shown.room = 400;
    fitWidgets(main, () => {});
    expect(without("end")).toBeUndefined();
  });
});
