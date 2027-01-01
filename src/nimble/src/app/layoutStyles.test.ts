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

it("wraps a long output name instead of cutting off its end", () => {
  const name = styled("src/bar/device/device-panel.css", "bar-device-output-name");
  expect(name.whiteSpace).toBe("normal");
  expect(name.overflow).not.toBe("hidden");
});

it("marks switches and selections in a contrast theme", () => {
  const contrast = readFileSync("src/App.css", "utf8").split("@media (forced-colors: active) {")[1] ?? "";
  for (const part of [".sw {", '.sw[aria-checked="true"] {', '[aria-pressed="true"]', '[aria-current]:not([aria-current="false"])']) {
    expect(contrast).toContain(part);
  }
});
