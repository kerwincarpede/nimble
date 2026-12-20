import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const sheets: [string, string][] = readdirSync("src", { recursive: true, encoding: "utf8" })
  .filter((file) => file.endsWith(".css")).map((file) => [file.split("\\").join("/"), readFileSync(`src/${file}`, "utf8")]);

/** Every rule whose selector names a Workspaces page and whose body sets its width. */
function widthRules(): string[] {
  return sheets.flatMap(([file, css]) => [...css.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/([^{}]+)\{([^{}]*)\}/g)]
    .filter(([, selector, body]) => /\.wp-page\b/.test(selector) && /(^|;)\s*(max-|min-)?width\s*:/.test(body))
    .map(([, selector]) => `${file}: ${selector.trim()}`));
}

describe("the Workspaces page width", () => {
  it("is set once for every page, and no page narrows it", () => {
    expect(widthRules()).toEqual(["live-workspaces/pages.css: .wp-page"]);
  });
});
