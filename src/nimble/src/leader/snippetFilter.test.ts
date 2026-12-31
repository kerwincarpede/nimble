import { describe, expect, it } from "vitest";
import { appsLabel, excerpt, filterGroups, marksOf, matching, preview, searched, typedBy, type SnippetGroup } from "./snippetFilter";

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

  it("puts the group with the closest name first", () => {
    expect(names("a")).toEqual([["Everywhere", "Address", "Sign-off"], ["Slack", "Stand-up", "Résumé link"]]);
  });

  it("searches other apps only while there is a filter, and lists them last", () => {
    const elsewhere = [{ name: "Address in Paris", text: "", apps: ["Mail"] }];
    const selector = { groups, elsewhere, total: 5, problem: null };
    expect(searched(selector, " ")).toBe(groups);
    expect(searched(selector, "address").map(({ title }) => title)).toEqual(["Everywhere", "Other apps"]);
    expect(searched(selector, "paris")).toEqual([{ title: "Other apps", snippets: elsewhere, elsewhere: true }]);
  });

  it("marks what matched in a name", () => {
    const marked = (name: string, filter: string, text = "") => {
      let shown = name;
      for (const [from, to] of marksOf({ name, text, apps: [] }, filter).reverse()) shown = `${shown.slice(0, from)}[${shown.slice(from, to)}]${shown.slice(to)}`;
      return shown;
    };
    expect(marked("Résumé intro", "resume")).toBe("[Résumé] intro");
    expect(marked("Re\u0301sume\u0301 intro", "resume")).toBe("[Re\u0301sume\u0301] intro");
    expect(marked("Old PR review", "review pr")).toBe("Old [PR] [review]");
    expect(marked("PR review", "prr")).toBe("[PR] [r]eview");
    expect(marked("Express", "press")).toBe("Ex[press]");
    expect(marked("Address", "address add")).toBe("[Address]");
    expect(marked("👋 Hello", "hello")).toBe("👋 [Hello]");
    expect(marked("한글", "하")).toBe("[한]글");
    expect(marked("Sign-off", "regards", "Kind regards")).toBe("Sign-off");
    expect(marked("Sign-off", "sign regards", "Kind regards")).toBe("[Sign]-off");
    expect(marked("Sign-off", " ")).toBe("Sign-off");
    expect(marked("Sign-off", "zzz")).toBe("Sign-off");
  });

  it("names a snippet's apps in little room", () => {
    expect([[], ["Mail"], ["Slack", "Teams", "Mail"]].map(appsLabel)).toEqual(["", "Mail", "Slack +2"]);
  });

  it("keeps line breaks in an excerpt, without runs of empty lines", () => {
    expect(excerpt("\n  \nHi\n\n \n\nthere\nyou\n\n")).toBe("Hi\n\nthere\nyou");
  });

  it("shows a snippet's text on one line", () => {
    expect(preview("Hi\n\n  there\tyou ")).toBe("Hi there you");
  });

  it("reads the characters of named keys", () => {
    expect(["Space", "Numpad4", "NumpadDivide", "é", "A", "F1", "Tab"].map(typedBy)).toEqual([" ", "4", "/", "é", "A", null, null]);
  });
});
