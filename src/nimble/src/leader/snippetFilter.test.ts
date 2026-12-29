import { describe, expect, it } from "vitest";
import { filterGroups, preview, typedBy, type SnippetGroup } from "./snippetFilter";

const groups: SnippetGroup[] = [
  { title: "Slack", snippets: [{ name: "Stand-up", text: "Yesterday, the résumé" }, { name: "Résumé link", text: "https://example.com" }] },
  { title: "Everywhere", snippets: [{ name: "Address", text: "1 Main Road" }, { name: "Sign-off", text: "Kind regards" }] },
];
const names = (filter: string) => filterGroups(groups, filter).map(({ title, snippets }) => [title, ...snippets.map(({ name }) => name)]);

describe("snippet filter", () => {
  it("puts names before text, ignoring case and accents, and keeps the groups", () => {
    expect(names("RESUME")).toEqual([["Slack", "Résumé link", "Stand-up"]]);
    expect(names("main")).toEqual([["Everywhere", "Address"]]);
    expect(names("s")).toEqual([["Slack", "Stand-up", "Résumé link"], ["Everywhere", "Address", "Sign-off"]]);
    expect(names("zzz")).toEqual([]);
    expect(filterGroups(groups, "  ")).toBe(groups);
  });

  it("shows a snippet's text on one line", () => {
    expect(preview("Hi\n\n  there\tyou ")).toBe("Hi there you");
  });

  it("reads the characters of named keys", () => {
    expect(["Space", "Numpad4", "NumpadDivide", "é", "A", "F1", "Tab"].map(typedBy)).toEqual([" ", "4", "/", "é", "A", null, null]);
  });
});
