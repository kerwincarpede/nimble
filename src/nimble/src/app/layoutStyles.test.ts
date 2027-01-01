import { readFileSync } from "node:fs";
import { afterEach, expect, it } from "vitest";

function styled(file: string, name: string) {
  const sheet = document.createElement("style");
  sheet.textContent = readFileSync(file, "utf8");
  document.head.append(sheet);
  const part = document.createElement("div");
  part.className = name;
  document.body.append(part);
  return getComputedStyle(part);
}

afterEach(() => {
  document.head.replaceChildren();
  document.body.replaceChildren();
});

it.each([
  ["src/live-workspaces/pages.css", "wp-main"],
  ["src/workspace/benches.css", "wi-scroll"],
])("keeps hidden text inside the area that scrolls in %s", (file, name) => {
  expect(styled(file, name).position).toBe("relative");
});
