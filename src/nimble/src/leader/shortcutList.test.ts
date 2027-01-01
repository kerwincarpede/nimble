import { describe, expect, it } from "vitest";
import { appItem } from "../onboarding/setup";
import type { InstalledApp, Profile } from "../workspace/api";
import { labelOf } from "./keymap";
import { assignKey, hyperPressed, idOf, lanesOf, listThings, newClash, openOn, searchThings, sectionsOf, suggestFor, takenKeys, typedThing, withTyped, type Grouping } from "./shortcutList";
import { newLeader, type Leader, type MenuItem } from "./types";

const app = (name: string): InstalledApp => ({ name, app: { kind: "desktopId", id: `${name}.desktop` } });
const FIREFOX = app("Firefox");
const FILES = app("Files");
const CODE = app("Visual Studio Code");
const opens = (key: string, which: InstalledApp) => appItem(key, which, "linux");
const menu = (key: string, items: MenuItem[]): MenuItem => ({ type: "submenu", key, label: "Apps", items });
const leader = (id: string, items: MenuItem[], mode: "shortcut" | "hyper" = "shortcut"): Leader =>
  ({ ...newLeader(id), id, trigger: { key: mode === "hyper" ? "Hyper" : "Control+Alt+Space", mode, holdMs: 300 }, items });
const shape = (items: MenuItem[]): Record<string, unknown> => Object.fromEntries(items.map((item) => [item.key, item.type === "submenu" ? shape(item.items) : labelOf(item)]));
const list = (leaders: Leader[], installed = [FIREFOX, FILES, CODE], profiles: Profile[] = []) => listThings(lanesOf(leaders, true), installed, [], profiles, "linux");

describe("listing what shortcuts open", () => {
  it("gathers every shortcut of an app, by leader and then shortest first", () => {
    const leaders = [leader("hyper", [opens("b", FIREFOX)], "hyper"), leader("main", [menu("a", [opens("f", FIREFOX)]), opens("w", FIREFOX)]), leader("two", [opens("x", FIREFOX)])];
    const firefox = list(leaders).find(({ name }) => name === "Firefox");
    expect(firefox?.cuts).toEqual([{ leaderId: "main", path: ["w"] }, { leaderId: "main", path: ["a", "f"] }, { leaderId: "two", path: ["x"] }, { leaderId: "hyper", path: ["b"] }]);
  });

  it("lists Benches, links and apps that are not installed beside the installed apps", () => {
    const site = typedThing("https://www.example.com/docs/", "linux")!;
    const things = list([leader("main", [{ ...site.sample, key: "e" }, opens("g", app("Gone"))])], [FILES], [{ id: "shop", name: "Shop", items: [] }]);
    expect(things.map(({ name, detail }) => [name, detail])).toEqual([["example.com", "Website · example.com/docs"], ["Files", ""], ["Gone", "Not installed here"], ["Shop", "Bench"]]);
    const grouped = (grouping: Grouping) => sectionsOf(things, grouping).map(({ title, things: rows }) => [title, rows.map(({ name }) => name)]);
    expect(grouped("none")).toEqual([["", ["example.com", "Files", "Gone", "Shop"]]]);
    expect(grouped("open")).toEqual([["Not open", ["example.com", "Files", "Gone", "Shop"]]]);
    expect(grouped("shortcuts")).toEqual([["With shortcuts", ["example.com", "Gone"]], ["Without shortcuts", ["Files", "Shop"]]]);
    expect(grouped("type")).toEqual([["Apps", ["Files", "Gone"]], ["Websites", ["example.com"]], ["Benches", ["Shop"]]]);
  });

  it("keeps an app opened in a folder apart from the app itself", () => {
    const project = opens("p", CODE);
    if (project.type === "action") project.action = { ...project.action, label: "Project", targets: { ...project.action.targets, linux: { type: "app", app: CODE.app, folder: "~/project" } } };
    const things = list([leader("main", [project])], [CODE]);
    expect(things.map(({ name, detail, cuts }) => [name, detail, cuts.length])).toEqual([["Project", "App · ~/project", 1], ["Visual Studio Code", "", 0]]);
  });

  it("lists each app that shares a program, with its own shortcut", () => {
    const app = { kind: "exe", path: "C:\\Chrome\\chrome_proxy.exe" } as const;
    const mail: InstalledApp = { name: "Mail", app, args: ["--app-id=mail"] };
    const maps: InstalledApp = { name: "Maps", app, args: ["--app-id=maps"] };
    const things = listThings(lanesOf([leader("main", [appItem("m", maps, "windows")])], false), [mail, maps], [], [], "windows");
    expect(things.map(({ name, detail, cuts }) => [name, detail, cuts.length])).toEqual([["Mail", "", 0], ["Maps", "", 1]]);
  });

  it("keeps an app's shortcut after the app updates into a new version folder", () => {
    const discord = (version: string, args?: string[]): MenuItem => {
      const item = appItem("d", { name: "Discord", app: { kind: "exe", path: `C:\\Users\\Me\\AppData\\Local\\Discord\\${version}\\Discord.exe` } }, "windows");
      const target = item.type === "action" ? item.action.targets.windows : null;
      if (target?.type === "app" && args) target.args = args;
      return item;
    };
    const now: InstalledApp = { name: "Discord", app: { kind: "exe", path: "c:/Users/Me/AppData/Local/Discord/app-1.0.9002/Discord.exe" } };
    const things = (...items: MenuItem[]) => listThings(lanesOf([leader("main", items)], false), [now], [], [], "windows").map(({ detail, cuts }) => [detail, cuts.length]);
    expect(things(discord("app-1.0.9001"))).toEqual([["", 1]]);
    expect(things(discord("beta"))).toEqual([["", 0], ["Not installed here", 1]]);
    expect(things(discord("app-1.0.9001", ["--quiet"]), { ...discord("app-1.0.9002", ["--quiet"]), key: "e" })).toEqual([["", 0], ["App · --quiet", 2]]);
  });

  it("finds an app by its name, its initials and its key", () => {
    const leaders = [leader("main", [opens("f", CODE)])];
    const names = (query: string) => searchThings(list(leaders), query, lanesOf(leaders, false)[0]).map(({ name }) => name);
    expect(names("fire")).toEqual(["Firefox"]);
    expect(names("vsc")).toEqual(["Visual Studio Code"]);
    expect(names("f")).toEqual(["Visual Studio Code", "Files", "Firefox"]);
    expect(names("zzz")).toEqual([]);
  });
});

describe("typing something new", () => {
  const target = (query: string, platform: "macos" | "linux" | "windows" = "linux") => {
    const sample = typedThing(query, platform)?.sample;
    return sample?.type === "action" ? sample.action.targets[platform] : null;
  };

  it("reads links, folders and commands", () => {
    expect(target("github.com/notifications")).toEqual({ type: "url", url: "https://github.com/notifications" });
    expect(target("localhost:3000")).toEqual({ type: "url", url: "http://localhost:3000" });
    expect(target("raycast://extensions/x")).toEqual({ type: "url", url: "raycast://extensions/x" });
    expect(target("~/Projects")).toEqual({ type: "folder", path: "~/Projects" });
    expect(target("C:\\Projects", "windows")).toEqual({ type: "folder", path: "C:\\Projects" });
    expect(target("> make test")).toMatchObject({ type: "command", command: { mode: "shell", script: "make test" } });
  });

  it("lists what you typed before similar links, and after apps", () => {
    const similar = { ...typedThing("example.com/docs", "linux")!, detail: "Website · example.com/docs" };
    const leaders = [leader("main", [{ ...similar.sample, key: "e" }])];
    const found = searchThings(list(leaders, [app("example.com viewer")]), "example.com", lanesOf(leaders, false)[0]);
    expect(withTyped(found, typedThing("example.com", "linux")!).map(({ name, cuts }) => [name, cuts.length])).toEqual([["example.com viewer", 0], ["example.com", 0], ["example.com", 1]]);
  });

  it("takes an app's name as a search", () => {
    for (const text of ["", "firefox", "visual studio", "/", ">", "C:\\Projects"]) expect(typedThing(text, "linux")).toBeNull();
  });
});

describe("placing a key", () => {
  const lane = (leaders: Leader[], id: string) => lanesOf(leaders, true).find((each) => each.id === id)!;

  it("adds another shortcut and keeps the ones the app has, with an action of its own", () => {
    const leaders = [leader("main", [opens("f", FIREFOX)])];
    const [next] = assignKey(leaders, lane(leaders, "main"), [], "w", leaders[0].items[0]);
    expect(shape(next.items)).toEqual({ f: "Firefox", w: "Firefox" });
    const ids = next.items.map((item) => item.type === "action" && item.action.id);
    expect(new Set(ids).size).toBe(2);
  });

  it("moves a changed shortcut between menus and leaders, and creates the Hyper leader", () => {
    const leaders = [leader("main", [opens("f", FIREFOX), menu("a", [opens("w", FILES)])])];
    const inside = assignKey(leaders, lane(leaders, "main"), ["a"], "w", leaders[0].items[0], { from: { leaderId: "main", path: ["f"] } });
    expect(shape(inside[0].items)).toEqual({ a: { w: "Firefox" } });
    const hyper = assignKey(inside, lanesOf(inside, true)[1], [], "f", leaders[0].items[0], { from: { leaderId: "main", path: ["a", "w"] } });
    expect(hyper.map(({ trigger, items }) => [trigger.mode, shape(items)])).toEqual([["shortcut", { a: {} }], ["hyper", { f: "Firefox" }]]);
  });

  it("treats Hyper keys without their case, and leader keys with it", () => {
    const leaders = [leader("main", [opens("F", FIREFOX)]), leader("hyper", [opens("F", FIREFOX)], "hyper")];
    expect(takenKeys(lane(leaders, "main"), [])).toEqual(["F"]);
    expect(takenKeys(lane(leaders, "hyper"), [])).toEqual(["f"]);
  });

  it("notices a Hyper shortcut another leader already opens with", () => {
    const other = { ...leader("other", []), trigger: { key: "Hyper+KeyF", mode: "shortcut" as const, holdMs: 300 } };
    const leaders = [other, leader("hyper", [], "hyper")];
    expect(newClash(leaders, assignKey(leaders, lane(leaders, "hyper"), [], "f", opens("", FIREFOX)))).toBe(true);
    expect(newClash(leaders, assignKey(leaders, lane(leaders, "hyper"), [], "g", opens("", FIREFOX)))).toBe(false);
  });

  it("chooses the Workspace for every shortcut of an app, and goes back to the focused one", () => {
    const leaders = [leader("main", [opens("f", FIREFOX), menu("a", [opens("w", FIREFOX)])])];
    const cuts = list(leaders).find(({ name }) => name === "Firefox")!.cuts;
    const placed = openOn(leaders, cuts, "mail");
    expect(JSON.stringify(placed).match(/"opensOn":"mail"/g)).toHaveLength(2);
    expect(openOn(placed, cuts, undefined)).toEqual(leaders);
  });
});

describe("suggesting and reading keys", () => {
  it("prefers the first letter of each word, then the name, then any letter", () => {
    expect(suggestFor("Visual Studio Code", [])).toBe("v");
    expect(suggestFor("Visual Studio Code", ["v"])).toBe("s");
    expect(suggestFor("Up", ["u", "p"])).toBe("a");
    expect(suggestFor("Up", "abcdefghijklmnopqrstuvwxyz")).toBeNull();
  });

  it("reads the key held with Hyper from its place", () => {
    expect(hyperPressed({ code: "KeyS", key: "Í", keyCode: 83 }, "macos")).toBe("s");
    expect(hyperPressed({ code: "Digit4", key: "$", keyCode: 52 }, "windows")).toBe("4");
    expect(hyperPressed({ code: "Comma", key: "<", keyCode: 188 }, "macos")).toBe(",");
    expect(hyperPressed({ code: "F5", key: "F5", keyCode: 116 }, "macos")).toBe("F5");
    expect(hyperPressed({ code: "ShiftLeft", key: "Shift", keyCode: 16 }, "macos")).toBeNull();
  });

  it("gives the same thing the same ID whatever its key", () => {
    expect(idOf(opens("a", FIREFOX), "linux")).toBe(idOf(opens("b", FIREFOX), "linux"));
    expect(idOf(opens("a", FIREFOX), "macos")).not.toBe(idOf(opens("a", FILES), "macos"));
  });
});

it("lists snippet cuts under Snippets, one row for each snippet", () => {
  const things = list([leader("main", [
    { type: "snippets", key: "s", label: "Snippets" },
    { type: "snippet", key: "e", label: "Email address", snippet: "Email address" },
    menu("m", [{ type: "snippet", key: "h", label: "Where I live", snippet: "Home address" }, { type: "snippet", key: "x", label: "Mail me", snippet: "Email address" }]),
  ])], []);
  expect(things.map(({ name, detail, cuts }) => [name, detail, cuts.length])).toEqual([
    ["Email address", "Pastes a snippet", 2], ["Snippets", "Finds and pastes text", 1], ["Where I live", "Pastes Home address", 1],
  ]);
  expect(sectionsOf(things, "type").map(({ title, things: rows }) => [title, rows.length])).toEqual([["Snippets", 3]]);
  expect(searchThings(things, "home", null).map(({ name }) => name)).toEqual(["Where I live"]);
});
