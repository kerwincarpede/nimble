import { globSync, readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { hoverPanel, markPointed } from "./hover";

it("finds the panel a reading opens on hover and ignores everything else", () => {
  document.body.innerHTML = `
    <button data-panel-trigger class="bar-slot bar-ai-reading"><span id="mark"></span></button>
    <button data-panel-trigger class="bar-slot bar-device-clock" id="clock"></button>
    <button data-panel-trigger class="bar-slot bar-device-widget bar-network" id="network"></button>
    <button data-panel-trigger class="bar-slot bar-device-widget bar-bluetooth" id="bluetooth"></button>
    <button data-panel-trigger class="bar-slot bar-device-widget bar-teams" id="teams"></button>
    <button data-panel-trigger class="bar-slot" id="workspace"></button>
    <button class="bar-slot bar-system-cpu" id="plain"></button>`;
  expect(hoverPanel(document.getElementById("mark"))?.id).toBe("aiUsage");
  expect(hoverPanel(document.getElementById("clock"))?.id).toBe("clock");
  expect(hoverPanel(document.getElementById("network"))?.id).toBe("network");
  expect(hoverPanel(document.getElementById("bluetooth"))?.id).toBe("bluetooth");
  expect(hoverPanel(document.getElementById("teams"))?.id).toBe("teams");
  expect(hoverPanel(document.getElementById("workspace"))).toBeNull();
  expect(hoverPanel(document.getElementById("plain"))).toBeNull();
  expect(hoverPanel(null)).toBeNull();
});

it("uses the nearest reading in the padding of a grouped capsule", () => {
  const capsule = document.createElement("div");
  capsule.className = "bar-cap";
  for (const [index, name] of ["cpu", "memory"].entries()) {
    const button = document.createElement("button");
    button.dataset.panelTrigger = "";
    button.className = "bar-system-" + name;
    button.getBoundingClientRect = () => new DOMRect(5 + index * 55, 4, 50, 24);
    capsule.append(button);
  }
  expect(hoverPanel(capsule, 2, 12)?.id).toBe("cpu");
  expect(hoverPanel(capsule, 95, 2)?.id).toBe("memory");
});

it("marks what the pointer is over and everything around it inside the bar, writing only when that changes", () => {
  document.body.innerHTML = `<main><nav><button id="one"><i></i></button><button id="two"></button></nav></main>`;
  const bar = document.querySelector("main") as HTMLElement;
  const marks = () => Array.from(document.querySelectorAll("[data-pointed]")).map((element) => element.id || element.localName);
  const observer = new MutationObserver(() => {});
  observer.observe(document.body, { subtree: true, attributes: true });
  const writes = () => observer.takeRecords().length;

  let marked = markPointed([], bar, document.querySelector("i"));
  expect(marks()).toEqual(["nav", "one", "i"]);
  writes();
  marked = markPointed(marked, bar, document.querySelector("i"));
  expect(writes()).toBe(0);

  marked = markPointed(marked, bar, document.getElementById("two"));
  expect(marks()).toEqual(["nav", "two"]);
  marked = markPointed(marked, bar, bar);
  expect(marks()).toEqual([]);
  marked = markPointed(marked, bar, document.getElementById("two"));
  marked = markPointed(marked, bar, document.body);
  expect(marks()).toEqual([]);
  marked = markPointed(marked, bar, document.getElementById("one"));
  expect(markPointed(marked, bar, null)).toEqual([]);
  expect(marks()).toEqual([]);
  observer.disconnect();
});

it("leaves no bar style waiting for :hover, which WebKit does not keep current in a window that is not key", () => {
  const waiting = globSync("src/bar/**/*.css").filter((file) => readFileSync(file, "utf8").includes(":hover"));
  expect(waiting).toEqual([]);
});
