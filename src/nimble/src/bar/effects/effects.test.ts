import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it } from "vitest";
import { applyCss } from "../../test/css";
import { BAR_MOTION_CSS } from "../../test/barCss";

let cleanup: (() => void) | null = null;
afterEach(() => {
  cleanup?.();
  cleanup = null;
  document.body.replaceChildren();
});

/** A preset bar on `side` with the given profile, its surface or islands, capsules and a current Workspace. */
function presetBar(effects: string | null, side = "top", length = "full"): HTMLElement {
  cleanup = applyCss("src/bar/bar.css", ...BAR_MOTION_CSS);
  const bar = document.createElement("main");
  bar.className = `workspace-bar bar-preset${side === "left" || side === "right" ? " bar-rail" : ""}`;
  bar.dataset.intro = "";
  bar.dataset.hover = "";
  bar.dataset.side = side;
  bar.dataset.length = length;
  bar.dataset.open = "grow";
  if (effects) bar.dataset.effects = effects;
  const zones = ["start", "centre", "end"].map((name) =>
    `<div class="bar-preset-zone bar-preset-${name}"><div class="bar-cap"><button class="bar-slot" ${name === "start" ? 'aria-current="true"' : ""}></button></div></div>`);
  bar.innerHTML = length === "islands"
    ? zones.map((zone, index) => `<div class="bar-preset-island" data-zone="${["start", "centre", "end"][index]}">${zone}</div>`).join("")
    : `<div class="bar-preset-surface">${zones.join("")}</div><section class="bar-panel"></section>`;
  document.body.append(bar);
  return bar;
}

const style = (element: Element | null) => getComputedStyle(element!);
/** The animation's name. jsdom keeps the shorthand and a later animation-name apart, so the longhand wins when set. */
const name = (element: Element | null) => {
  const own = style(element).animationName;
  return own && own !== "none" ? own : style(element).animation.split(" ")[0] || "none";
};
/** When the element's animation ends: its delay plus its duration, in ms. */
const ends = (element: Element | null) => {
  const duration = Number(/ (\d+)ms/.exec(style(element).animation)?.[1] ?? 0);
  return duration + (Number.parseFloat(style(element).animationDelay) || 0);
};

describe("Nimble's motion", () => {
  it("drops capsules in and settles them on hover only where no other profile is set", () => {
    const nimble = presetBar(null);
    expect(name(nimble.querySelector(".bar-cap"))).toBe("bar-cap-in");
    expect(name(nimble.querySelector(".bar-preset-surface"))).toBe("bar-surface-in");
    expect(name(nimble.querySelector("[aria-current]"))).toBe("bar-current-in");
    expect(style(nimble.querySelector(".bar-cap")).transition).toContain("transform");
    cleanup?.();
    document.body.replaceChildren();
    const quiet = presetBar("quiet");
    expect(name(quiet.querySelector(".bar-cap"))).not.toBe("bar-cap-in");
    expect(name(quiet.querySelector("[aria-current]"))).not.toBe("bar-current-in");
    expect(style(quiet.querySelector(".bar-cap")).transition).not.toContain("var(--motion-fast)");
  });
});

describe("each preset's own motion", () => {
  it("fades Strip in, quietly: no drop, no bounce, no glide of the capsules", () => {
    const bar = presetBar("quiet");
    expect(style(bar.querySelector(".bar-preset-surface")).animation).toBe("fx-quiet-in 120ms linear both");
    expect(name(bar.querySelector(".bar-cap"))).toBe("none");
    expect(name(bar.querySelector("[aria-current]"))).toBe("none");
  });

  it.each([
    ["left", "fx-slide-in"],
    ["right", "fx-slide-in-right"],
  ])("slides Rail in from its %s edge, then fades its groups in one after another", (side, keyframe) => {
    const bar = presetBar("slide", side);
    expect(name(bar.querySelector(".bar-preset-surface"))).toBe(keyframe);
    const zones = [...bar.querySelectorAll(".bar-preset-zone")];
    expect(zones.map(name)).toEqual(["fx-slide-group", "fx-slide-group", "fx-slide-group"]);
    expect(zones.map((zone) => style(zone).animationDelay)).toEqual(["80ms", "110ms", "140ms"]);
    expect(Math.max(...zones.map(ends))).toBeLessThanOrEqual(300);
  });

  it.each([
    ["top", "fx-rise"],
    ["bottom", "fx-rise-up"],
  ])("rises Card from its %s edge as it fades in, and lifts a reading on hover", (side, keyframe) => {
    const bar = presetBar("rise", side, "floating");
    expect(name(bar.querySelector(".bar-preset-surface"))).toBe(keyframe);
    expect(style(bar.querySelector(".bar-cap > .bar-slot")).transition).toContain("transform 120ms");
  });

  it("spreads Islands out from the middle island, which keeps its centring transform", () => {
    const bar = presetBar("spread", "top", "islands");
    const [start, centre, end] = [...bar.querySelectorAll<HTMLElement>(".bar-preset-island")];
    expect([start, centre, end].map(name)).toEqual(["fx-spread", "fx-spread", "fx-spread"]);
    expect(style(centre).animationDelay).toBe("0s");
    expect([start, end].map((island) => style(island).animationDelay)).toEqual(["60ms", "60ms"]);
    expect(Math.max(...[start, centre, end].map(ends))).toBeLessThanOrEqual(300);
    expect([start, end].map((island) => style(island).getPropertyValue("--fx-from"))).toEqual(["32px", "-32px"]);
    expect(style(centre).getPropertyValue("--fx-at")).toBe("translateX(-50%)");
    expect(style(start).transition).toContain("transform 120ms");
  });

  it.each([
    ["top", "fx-morph-panel"],
    ["bottom", "fx-morph-panel-up"],
  ])("grows Pill out of its centre, and its panels out of the pill on the %s", (side, panel) => {
    const bar = presetBar("morph", side, "fit");
    expect(style(bar.querySelector(".bar-preset-surface")).animation).toContain("fx-morph 260ms");
    expect(style(bar.querySelector(".bar-preset-surface")).animation).toContain("backwards");
    expect(name(bar.querySelector(".bar-panel"))).toBe(panel);
  });

  it("keeps a panel growing from its capsule's pivot on a bottom or side bar, whatever the profile", () => {
    cleanup = applyCss("src/bar/bar.css", "src/bar/panels/panels.css", ...BAR_MOTION_CSS);
    for (const [side, layout, origin] of [["bottom", "bar-bottom", "bottom"], ["left", "bar-rail", "left"], ["right", "bar-rail bar-rail-right", "right"]]) {
      for (const effects of ["quiet", "slide", "rise", "spread", "morph"]) {
        const bar = document.createElement("main");
        bar.className = `workspace-bar bar-preset ${layout}`;
        Object.assign(bar.dataset, { side, open: "grow", effects });
        bar.innerHTML = '<section class="bar-panel"></section>';
        document.body.append(bar);
        expect(style(bar.querySelector(".bar-panel")).transformOrigin, `${effects} ${side}`).toContain("var(--panel-pivot");
        expect(style(bar.querySelector(".bar-panel")).transformOrigin, `${effects} ${side}`).toContain(origin);
        bar.remove();
      }
    }
  });
});

describe("every profile stays calm", () => {
  const profiles = ["quiet", "slide", "rise", "spread", "morph"];
  const text = (profile: string) => readFileSync(`src/bar/effects/${profile}.css`, "utf8");

  it.each(profiles)("%s finishes every move within 300 ms, never loops, and keys only off its own data-effects value", (profile) => {
    const sheet = text(profile).replace(/\/\*[\s\S]*?\*\//g, "");
    const durations = [...sheet.matchAll(/(\d+)ms/g)].map((match) => Number(match[1]));
    expect(Math.max(...durations)).toBeLessThan(300);
    expect(sheet).not.toMatch(/infinite/);
    for (const rule of sheet.matchAll(/^([^@\s{}][^{}]*)\{/gm)) {
      expect(rule[1], rule[1]).toMatch(/\[data-effects="(quiet|slide|rise|spread|morph)"\]/);
    }
  });
});
