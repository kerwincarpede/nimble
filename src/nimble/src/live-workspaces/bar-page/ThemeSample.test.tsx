import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { paletteOptions } from "../../bar/themes/paletteChoices";
import { THEMES } from "../../bar/themes/themes";
import { barsFor, HISENSE, ownerSetup } from "../../test/mockBarSettings";
import { ThemeSample } from "./ThemeSample";

const pictures = (container: HTMLElement) => [...container.querySelectorAll<SVGElement>("svg")];

describe("a theme's thumbnail", () => {
  it("shows the Workspaces and the time in the theme's own look, hidden from screen readers", () => {
    for (const theme of Object.values(THEMES)) {
      const { container, unmount } = render(<ThemeSample skin={theme.id} />);
      const [picture] = pictures(container);
      expect(picture, theme.name).toHaveAttribute("data-skin", theme.id);
      expect(picture, theme.name).toHaveAttribute("aria-hidden", "true");
      // Halo's island numbers only the current Workspace; the others are dots. Tide's discs show pictures.
      const shown = { island: "2", names: "1Draft2Notes3Web", discs: /^9:41$/ }[theme.sample.body as string] ?? "123";
      expect(picture, theme.name).toHaveTextContent(shown);
      expect(picture, theme.name).toHaveTextContent("9:41");
      unmount();
    }
  });

  it("puts everything in the middle for a theme with one place", () => {
    const { container } = render(<ThemeSample skin="monolith" centred />);
    expect(pictures(container)[0]).not.toHaveTextContent("9:41");
  });

  it("draws a palette twice, dark then light, in its own colours", () => {
    const [, palette] = paletteOptions(THEMES.ember);
    const { container } = render(<ThemeSample skin="ember" palette={palette} split />);
    const [dark, light] = pictures(container);
    expect(dark).toHaveAttribute("data-appearance", "dark");
    expect(light).toHaveAttribute("data-appearance", "light");
    expect(dark.getAttribute("style")).toContain(palette.colours!.dark.accent);
    expect(light.getAttribute("style")).toContain(palette.colours!.light.accent);
  });

  it("draws a theme file's bar at the edge the file sets", () => {
    const setup = { ...ownerSetup(), files: [{ id: "side", name: "Side", position: "left" as const }] };
    const [bar] = barsFor(setup, HISENSE, "side", "left");
    const { container } = render(<ThemeSample bar={bar} />);
    expect(pictures(container)[0]).toHaveAttribute("data-edge", "left");
  });
});
