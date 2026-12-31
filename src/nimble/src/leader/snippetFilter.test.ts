import { describe, expect, it } from "vitest";
import { filterGroups, matching, preview, typedBy, type SnippetGroup } from "./snippetFilter";

const groups: SnippetGroup[] = [
  { title: "Slack", snippets: [{ name: "Stand-up", text: "Yesterday, the résumé", apps: [] }, { name: "Résumé link", text: "https://example.com", apps: [] }] },
  { title: "Everywhere", snippets: [{ name: "Address", text: "1 Main Road", apps: [] }, { name: "Sign-off", text: "Kind regards", apps: [] }] },
];
const names = (filter: string) => filterGroups(groups, filter).map(({ title, snippets }) => [title, ...snippets.map(({ name }) => name)]);

describe("snippet filter", () => {
  it("puts names before text, ignoring case and accents, and keeps the groups", () => {
    expect(names("RESUME")).toEqual([["Slack", "Résumé link", "Stand-up"]]);
    expect(names("main")).toEqual([["Everywhere", "Address"]]);
    expect(names("s")).toEqual([["Slack", "Stand-up", "Résumé link"], ["Everywhere", "Sign-off", "Address"]]);
    expect(names("zzz")).toEqual([]);
    expect(filterGroups(groups, "  ")).toBe(groups);
  });

  it("finds words in any order and puts the closest names first", () => {
    const saved = ["Old PR review", "Email address", "PR review", "Meeting link", "Express"].map((name) => ({ name, text: "", apps: name === "Meeting link" ? ["Slack"] : [] }));
    const found = (filter: string) => matching(saved, filter).map(({ name }) => name);
    expect(found("pr")).toEqual(["PR review", "Old PR review", "Express"]);
    expect(found("review pr")).toEqual(["Old PR review", "PR review"]);
    expect(found("prr")).toEqual(["Old PR review", "PR review"]);
    expect(found("mtg")).toEqual(["Meeting link"]);
    expect(found("emailaddress")).toEqual(["Email address"]);
    expect(found("link slack")).toEqual(["Meeting link"]);
    expect(found("x")).toEqual(["Express"]);
    expect(matching(saved, " ")).toBe(saved);
  });

  it("shows a snippet's text on one line", () => {
    expect(preview("Hi\n\n  there\tyou ")).toBe("Hi there you");
  });

  it("reads the characters of named keys", () => {
    expect(["Space", "Numpad4", "NumpadDivide", "é", "A", "F1", "Tab"].map(typedBy)).toEqual([" ", "4", "/", "é", "A", null, null]);
  });
});
