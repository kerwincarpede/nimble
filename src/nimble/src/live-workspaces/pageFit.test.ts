import { expect, it } from "vitest";
import { pageFit } from "./pageFit";

it("names every step a page is at or under, so styles follow the page's width and not the window's", () => {
  expect(pageFit(1500)).toBe("");
  expect(pageFit(935)).toBe("1240 1160 1020");
  expect(pageFit(800)).toBe("1240 1160 1020 900 800");
  expect(pageFit(422)).toBe("1240 1160 1020 900 800 560");
});
