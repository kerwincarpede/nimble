import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { applyCss } from "../test/css";
import { BAR_MOTION_CSS } from "../test/barCss";
import { DEFAULT_PRESET, storedPreset } from "./preset";
import { presetStyle } from "./presetStyle";

const css = readFileSync("src/bar/motion.css", "utf8");
const every = BAR_MOTION_CSS.map((file) => readFileSync(file, "utf8")).join("\n");

it("scales every bar duration by the preset's speed", () => {
  for (const token of ["--motion-fast", "--motion-base", "--motion-slow"]) {
    expect(css).toMatch(new RegExp(`${token}: calc\\(\\d+ms \\* var\\(--motion-speed`));
  }
  const look = presetStyle(storedPreset({ ...DEFAULT_PRESET, speed: 0.5, bounce: 0, stagger: 20, intro: false }));
  expect(look.style["--motion-speed"]).toBe("0.5");
  expect(look.style["--motion-spring"]).toBe("cubic-bezier(.34, 1.00, .64, 1)");
  expect(look.style["--motion-stagger"]).toBe("20ms");
  expect(look.data["data-intro"]).toBeUndefined();
  expect(presetStyle(undefined).data["data-intro"]).toBe("");
});

it("makes every bar animation and transition instant under Reduce motion", () => {
  const reduced = css.slice(css.indexOf("@media (prefers-reduced-motion: reduce)"));
  expect(reduced).toContain("animation: none !important");
  expect(reduced).toContain("transition: none !important");
  const animated = [...every.matchAll(/transition: (\w[\w-]*)/g)].map((match) => match[1]);
  expect(new Set(animated)).toEqual(new Set(["transform", "opacity", "none"]));
});

function reducedBlock(text: string): string {
  const start = text.indexOf("{", text.indexOf("@media (prefers-reduced-motion: reduce)")) + 1;
  let depth = 1;
  let end = start;
  while (depth > 0) {
    const char = text[end++];
    if (char === "{") depth += 1;
    if (char === "}") depth -= 1;
  }
  return text.slice(start, end - 1);
}

it("stills every element of a preset bar under Reduce motion, its surface and capsules too, in every profile", () => {
  const removeCss = applyCss("src/bar/bar.css", ...BAR_MOTION_CSS);
  const reduce = document.createElement("style");
  reduce.textContent = reducedBlock(css);
  document.head.append(reduce);
  const bar = document.createElement("main");
  bar.className = "workspace-bar bar-preset";
  bar.dataset.intro = "";
  bar.dataset.side = "top";
  bar.innerHTML = '<div class="bar-preset-surface"><div class="bar-preset-zone"><div class="bar-cap"><button class="bar-slot" aria-current="true"></button></div></div></div>';
  document.body.append(bar);
  try {
    for (const effects of [null, "quiet", "slide", "rise", "spread", "morph", "snap"]) {
      if (effects) bar.dataset.effects = effects;
      bar.dataset.hover = "";
      for (const element of [bar, ...bar.querySelectorAll("*")]) {
        expect(getComputedStyle(element).animation, `${effects}`).toBe("none");
        expect(getComputedStyle(element).transition, `${effects}`).toBe("none");
      }
    }
  } finally {
    bar.remove();
    reduce.remove();
    removeCss();
  }
});

it("animates only transform, opacity and clip-path in every bar keyframe", () => {
  const sheets = [...BAR_MOTION_CSS, "src/bar/bar.css"].map((file) => readFileSync(file, "utf8")).join("\n");
  const frames = [...sheets.matchAll(/@keyframes [\w-]+ \{([\s\S]*?)\n\}/g)].map((match) => match[1]);
  expect(frames.length).toBeGreaterThan(4);
  const properties = frames.flatMap((body) => [...body.matchAll(/([a-z-]+):/g)].map((match) => match[1]));
  expect(new Set(properties)).toEqual(new Set(["opacity", "transform", "clip-path"]));
});
