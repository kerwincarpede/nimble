import { describe, expect, it } from "vitest";
import { applyCss } from "../../test/css";

const SHEETS = ["bar.css", "notice/notice.css", ...["themes", "theme-panels", "capsule", "overdrive", "orchid", "folio", "transit", "tide"].map((name) => `themes/${name}.css`)]
  .map((name) => `src/bar/${name}`);
const SHADES = { glass: "--glass-shadow", monolith: "--monolith-shade", halo: "--halo-shadow", capsule: "--capsule-shadow", orchid: "--orchid-shade", tide: "--tide-shade" };

function bar(platform: string, skin: string, side = "top") {
  const root = document.createElement("main");
  root.className = "workspace-bar bar-preset";
  Object.assign(root.dataset, { platform, skin, side });
  root.style.setProperty("--glass-shadow", "0.9");
  root.innerHTML = `<div class="bar-notice" data-join="island" data-edge="${side}"></div><section class="bar-panel"></section>`;
  document.body.append(root);
  return root;
}

function withStyles(check: () => void) {
  const removeCss = applyCss(...SHEETS);
  try {
    check();
  } finally {
    removeCss();
    document.body.replaceChildren();
  }
}

describe("bar shadows", () => {
  it.each(Object.entries(SHADES))("draws no shadow round the %s bar on Windows, which would crop it", (skin, shade) => withStyles(() => {
    const value = (platform: string) => getComputedStyle(bar(platform, skin)).getPropertyValue(shade).trim();
    expect(["0", "var(--bar-shade)"]).toContain(value("windows"));
    for (const platform of ["macos", "linux"]) expect(["", "0", "var(--bar-shade)"]).not.toContain(value(platform));
  }));

  it.each(["glass", "monolith", "capsule", "orchid", "tide"])("draws no shadow round a %s layout notice on Windows", (skin) => withStyles(() => {
    for (const side of ["top", "bottom"]) {
      const filter = (platform: string) => getComputedStyle(bar(platform, skin, side).querySelector(".bar-notice")!).filter;
      expect(filter("windows")).toBe("none");
      expect(filter("macos")).toContain("drop-shadow");
    }
  }));

  it("keeps the shadow under an open panel on Windows", () => withStyles(() => {
    for (const skin of ["monolith", "orchid", "tide", "capsule"]) {
      const shadow = (platform: string) => getComputedStyle(bar(platform, skin).querySelector(".bar-panel")!).boxShadow;
      expect(shadow("windows")).toBe(shadow("macos"));
      expect(shadow("windows")).not.toBe("");
    }
  }));
});
