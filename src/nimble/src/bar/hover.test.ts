import { expect, it } from "vitest";
import { hoverPanel } from "./hover";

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
