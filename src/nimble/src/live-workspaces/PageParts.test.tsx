import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { applyCss } from "../test/css";
import { PageHead } from "./PageParts";

describe("PageHead", () => {
  it("draws the scope beside the title as one pill", () => {
    const removeCss = applyCss("src/live-workspaces/pages.css");
    try {
      render(<PageHead title="Layout and spacing" scope="Every Workspace" saveStatus={null} />);
      const tag = getComputedStyle(screen.getByText("Every Workspace"));
      expect(tag.display).toBe("inline-flex");
      expect(tag.whiteSpace).toBe("nowrap");
    } finally {
      removeCss();
    }
  });
});
