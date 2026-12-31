import { describe, expect, it } from "vitest";
import type { Leader, LeaderStatus, MenuItem } from "../leader/types";
import { keysFreedBy, routeToSnippet, routeToSnippets } from "./routes";

const snippets: MenuItem = { type: "snippets", key: "s", label: "Snippets" };
const leader = (id: string, items: MenuItem[], change: Partial<Leader["trigger"]> = {}): Leader => ({
  id, name: id, trigger: { key: "F5", mode: "shortcut", holdMs: 300, ...change }, helpMode: "always", helpDelayMs: 0, items,
});
const status = (change: Partial<LeaderStatus>): LeaderStatus => ({ error: null, suggestions: [], nativeInput: true, portal: { state: "notUsed" }, ...change });
const menu = (key: string, items: MenuItem[]): MenuItem => ({ type: "submenu", key, label: key, items });

describe("paste routes", () => {
  it("takes the shortest way through any leader", () => {
    const deep = leader("deep", [menu("t", [menu("u", [snippets])])]);
    const near = leader("near", [menu("t", [snippets])]);
    expect(routeToSnippets([deep, near], null)).toEqual({ leader: near, keys: ["t", "s"] });
    expect(routeToSnippets([], null)).toBeNull();
  });

  it("finds the cut that pastes one snippet", () => {
    const main = leader("main", [snippets, { type: "snippet", key: "e", label: "Mail", snippet: "Email" }]);
    expect(routeToSnippet([main], null, "Email")?.keys).toEqual(["e"]);
    expect(routeToSnippet([main], null, "Address")).toBeNull();
  });

  it("leaves out leaders that can't open", () => {
    const refused = leader("refused", [snippets]);
    const hyper = leader("hyper", [menu("t", [snippets])], { key: "Hyper", mode: "hyper" });
    const off = { supported: true, enabled: false, active: false, error: null };
    expect(routeToSnippets([leader("none", [snippets], { key: "" })], null)).toBeNull();
    expect(routeToSnippets([refused, hyper], status({ refused: ["refused"], hyper: { ...off, enabled: true } }))?.leader).toBe(hyper);
    expect(routeToSnippets([refused, hyper], status({ refused: ["refused"], hyper: off }))).toBeNull();
  });

  it("finds every key a deleted snippet frees", () => {
    const cut = (key: string, snippet = "Email"): MenuItem => ({ type: "snippet", key, label: snippet, snippet });
    const main = leader("main", [cut("e"), menu("t", [cut("e"), cut("a", "Address")])]);
    const hyper = leader("hyper", [cut("m")], { key: "", mode: "hyper" });
    expect(keysFreedBy("Email", [main, hyper], { enabled: true, modifier: "Alt", items: [cut("k"), menu("t", [cut("e")])] })).toEqual([
      { opens: "F5", keys: ["e"] }, { opens: "F5", keys: ["t", "e"] }, { opens: null, keys: ["m"] }, { opens: "Alt+K", keys: [] }, { opens: "Alt+T", keys: ["e"] },
    ]);
    expect(keysFreedBy("Gone", [main], null)).toEqual([]);
  });
});
