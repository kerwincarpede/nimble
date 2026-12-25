import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const styles = readFileSync("src/App.css", "utf8");
const markup = new DOMParser().parseFromString(readFileSync("index.html", "utf8"), "text/html");

function page(which: string | null) {
  const fresh = document.implementation.createHTMLDocument();
  const blocking = Array.from(markup.head.querySelectorAll("script:not([type], [src], [async], [defer])"));
  for (const script of blocking) {
    new Function("document", "location", script.textContent)(fresh, { search: which === null ? "" : `?window=${which}&label=bar-1` });
  }
  return fresh.documentElement;
}

describe("a window that shows the desktop through it", () => {
  it.each(["bar", "dropzone", "zone-overlay"])("has no page colour from the first paint in %s", (which) => {
    const name = page(which).className;
    expect(name).not.toBe("");
    const clear = /\n([^{}]+)\{ background: transparent; overflow: hidden; \}/.exec(styles)?.[1] ?? "";
    expect(clear.split(",").map((selector) => selector.trim())).toEqual(expect.arrayContaining([`html.${name}`, `.${name} body`]));
  });

  it("leaves Nimble's own window its page colour", () => {
    expect(page(null).className).toBe("");
    expect(page("unknown").className).toBe("");
  });

  it("keeps the bar and the zone editor dark", () => {
    expect(page("bar").dataset.theme).toBe("dark");
    expect(page("zone-overlay").dataset.theme).toBe("dark");
    expect(page("dropzone").dataset.theme).toBeUndefined();
  });
});
