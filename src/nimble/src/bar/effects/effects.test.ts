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
const name = (element: Element | null) => style(element).animation.split(" ")[0] || "none";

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
