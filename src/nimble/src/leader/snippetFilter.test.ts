import { describe, expect, it } from "vitest";
import { appsLabel, excerpt, matching, matchOf, preview, searched, typedBy, type SnippetGroup, type SnippetSelector } from "./snippetFilter";

const groups: SnippetGroup[] = [
  { title: "Slack", snippets: [{ name: "Stand-up", text: "Yesterday, the résumé", apps: [] }, { name: "Résumé link", text: "https://example.com", apps: [] }] },
  { title: "Everywhere", snippets: [{ name: "Address", text: "1 Main Road", apps: [] }, { name: "Sign-off", text: "Kind regards", apps: [] }] },
];
const library = (elsewhere: SnippetSelector["elsewhere"] = []): SnippetSelector => ({ groups, elsewhere, total: 5, problem: null });
const names = (filter: string) => searched(library(), filter).map(({ title, snippets }) => [title, ...snippets.map(({ name }) => name)]);

describe("snippet filter", () => {
  it("puts names before text, ignoring case and accents, and keeps the groups", () => {
    expect(names("RESUME")).toEqual([["Slack", "Résumé link"], ["Other matches", "Stand-up"]]);
    expect(names("main")).toEqual([["Everywhere", "Address"]]);
    expect(names("s")).toEqual([["Slack", "Stand-up", "Résumé link"], ["Everywhere", "Sign-off", "Address"]]);
    expect(names("zzz")).toEqual([]);
    expect(searched(library(), "  ")).toBe(groups);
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
    expect(names("a")).toEqual([["Everywhere", "Address"], ["Slack", "Stand-up"], ["Other matches", "Résumé link", "Sign-off"]]);
  });

  it("searches other apps only while there is a filter, and lists them last", () => {
    const elsewhere = [{ name: "Address in Paris", text: "", apps: ["Mail"] }];
    const selector = { groups, elsewhere, total: 5, problem: null };
    expect(searched(selector, " ")).toBe(groups);
    expect(searched(selector, "address").map(({ title }) => title)).toEqual(["Everywhere", "Other apps"]);
    expect(searched(selector, "paris")).toEqual([{ title: "Other apps", snippets: elsewhere }]);
  });

  it("puts every match by name before a match by text or app", () => {
    const elsewhere = [{ name: "Docker clean-up", text: "", apps: ["Terminal"] }, { name: "Notes", text: "", apps: ["Main window"] }];
    const chat = { name: "Standards", text: "Ask about docker", apps: ["Chat"] };
    const selector = { groups: [{ title: "Chat", snippets: [chat] }, groups[1]], elsewhere, total: 5, problem: null };
    const titled = (filter: string) => searched(selector, filter).map(({ title, snippets }) => [title, ...snippets.map(({ name }) => name)]);
    expect(titled("docker")).toEqual([["Other apps", "Docker clean-up"], ["Other matches", "Standards"]]);
    expect(titled("main")).toEqual([["Everywhere", "Address"], ["Other apps", "Notes"]]);
    const saved = [{ name: "PR review", text: "", apps: ["Teams"] }, { name: "Docker clean-up", text: "", apps: [] }, { name: "Email address", text: "", apps: [] }];
    expect(matching(saved, "ea").map(({ name }) => name)).toEqual(["Docker clean-up", "Email address", "PR review"]);
  });

  it("explains a match the name does not", () => {
    const explain = (text: string, apps: string[], filter: string, name = "Reply") => {
      const { name: named, app, line, marks } = matchOf({ name, text, apps }, filter);
      return { named: named.length, app, line, marked: marks.map(([from, to]) => line?.slice(from, to)) };
    };
    expect(explain("Hello there", ["Slack", "Teams"], "tea")).toEqual({ named: 0, app: "Teams", line: null, marked: [] });
    expect(explain("Hello\nthere", ["Slack"], "THERE")).toEqual({ named: 0, app: null, line: "Hello there", marked: ["there"] });
    expect(explain("Hello there", [], "re hello")).toEqual({ named: 1, app: null, line: "Hello there", marked: ["Hello"] });
    expect(explain("Hello there", ["Slack"], "reply slack")).toEqual({ named: 1, app: "Slack", line: null, marked: [] });
    expect(explain("Hello", ["Slack"], "repl")).toEqual({ named: 1, app: null, line: null, marked: [] });
    expect(explain("Hello", ["Slack"], "zzz")).toEqual({ named: 0, app: null, line: null, marked: [] });
    expect(explain("Hello", [], " ")).toEqual({ named: 0, app: null, line: null, marked: [] });
    const long = `${"Merci beaucoup déjà. ".repeat(40)}\n\nÀ bientôt,\nRenée`;
    expect(explain(long, [], "bientot")).toEqual({ named: 0, app: null, line: "…déjà. À bientôt, Renée", marked: ["bientôt"] });
    expect(explain(`${"x".repeat(60)}👋needle`, [], "needle").marked).toEqual(["needle"]);
  });

  it("marks what matched in a name", () => {
    const marked = (name: string, filter: string, text = "") => {
      let shown = name;
      for (const [from, to] of matchOf({ name, text, apps: [] }, filter).name.reverse()) shown = `${shown.slice(0, from)}[${shown.slice(from, to)}]${shown.slice(to)}`;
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

  it("closes the space a marker leaves before punctuation", () => {
    expect(preview("Hi {cursor},\n\nthanks {cursor}.")).toBe("Hi, thanks.");
    expect(preview("Hi ,\n\nthanks")).toBe("Hi, thanks");
    expect(preview("Dear {cursor} Lee ({cursor})")).toBe("Dear Lee ()");
    expect(preview("git add . && ls | wc")).toBe("git add . && ls | wc");
  });

  it("reads the characters of named keys", () => {
    expect(["Space", "Numpad4", "NumpadDivide", "é", "A", "F1", "Tab"].map(typedBy)).toEqual([" ", "4", "/", "é", "A", null, null]);
  });
});
