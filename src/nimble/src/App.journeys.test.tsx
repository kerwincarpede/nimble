import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import App from "./App";
import type { Leader, MenuItem } from "./leader/types";
import type { NamedWorkspace } from "./live-workspaces/api";
import { resetSettings } from "./runtime/settingStore";
import { applyBarRequest, HISENSE, MACBOOK, ownerSetup } from "./test/mockBarSettings";
import { mockWindow } from "./test/mockWindow";
import type { Profile } from "./workspace/api";

const SAVED = { timeout: 3000 };

beforeEach(() => localStorage.clear());

function workspace(name: string, more: Partial<NamedWorkspace> = {}): NamedWorkspace {
  return { id: name.toLowerCase(), name, color: null, displays: [], enter: [], leave: [], keys: [], benches: [], commands: [], ...more };
}

function leader(items: MenuItem[]): Leader {
  return { id: "main", name: "Main", trigger: { key: "F5", mode: "shortcut", holdMs: 300 }, helpMode: "delayed", helpDelayMs: 2000, items };
}

function bench(id: string, name: string): Profile {
  const off = { type: "unavailable" } as const;
  return { id, name, items: [{ id: `${id}-site`, label: "Site", targets: { macos: { type: "url", url: "https://a.example" }, windows: off, linux: off } }], layouts: [] };
}

function section(name: string) {
  return within(screen.getByRole("navigation", { name: "Sections" })).getByRole("button", { name });
}

async function open(user: UserEvent, name: string) {
  await user.click(section(name));
}

describe("a Bench that has a Leader Cuts key", () => {
  const shop: MenuItem = { type: "workspace", key: "s", label: "Launch Shop", profileId: "shop", mode: "activate" };
  const tools: MenuItem = { type: "submenu", key: "t", label: "Tools", items: [] };

  it("can be deleted, and other Leader Cuts changes are still saved", async () => {
    const user = userEvent.setup();
    const { saved } = mockWindow({ view: "workspaces", benches: [bench("shop", "Shop"), bench("play", "Play")], leaders: [leader([shop, tools])] });
    const { unmount } = render(<App />);
    await user.click(await screen.findByRole("button", { name: "More for Shop" }));
    await user.click(screen.getByRole("menuitem", { name: /Delete/ }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    await waitFor(() => expect(saved().benches.map(({ name }) => name)).toEqual(["Play"]), SAVED);

    await open(user, "Leader Cuts");
    const node = (label: string) => screen.getByRole("button", { name: label }).closest("li");
    await waitFor(() => expect(node("Launch Shop")).toHaveTextContent("Bench missing"));
    await user.click(screen.getByRole("button", { name: "Tools" }));
    const label = screen.getByRole("textbox", { name: "Label" });
    await user.clear(label);
    await user.type(label, "Utilities");
    await waitFor(() => expect(saved().leaders[0].items).toMatchObject([shop, { ...tools, label: "Utilities" }]), SAVED);

    unmount();
    render(<App />);
    expect(await screen.findByRole("button", { name: "Utilities" }, SAVED)).toBeInTheDocument();
  });
});

describe("unsaved Workspace shortcuts", () => {
  const direct = { "Alt+4": "workspace-switch Mail", "Super+8": "workspace-back" };

  const tree = () => within(screen.getByLabelText("Menu tree"));
  const layerRow = () => within(screen.getByRole("complementary", { name: "Leaders" })).getByText("Workspace shortcuts");

  async function edit(user: UserEvent, shortcut: string, action: string) {
    await user.click(tree().getByText(shortcut));
    await user.click(screen.getByLabelText("Does"));
    const picker = within(screen.getByLabelText("Choose an action"));
    await user.click(picker.getByRole("tab", { name: "Workspaces" }));
    await user.click(picker.getByRole("button", { name: action }));
  }

  it("are saved after the leader on the same page is renamed and a gap changes", async () => {
    resetSettings({ autosave: false });
    const user = userEvent.setup();
    const { saved, changeOutside } = mockWindow({ view: "leaders", leaders: [leader([])], workspaces: [workspace("Mail")], tiling: { shortcuts: { direct } } });
    render(<App />);
    await screen.findByLabelText("Keyboard map", {}, SAVED);
    await user.click(layerRow());
    await edit(user, "Last Workspace", "Next Workspace");

    await user.click(screen.getByLabelText("Edit Main"));
    const name = screen.getByLabelText("Leader name");
    await user.clear(name);
    await user.type(name, "Home");
    await user.click(screen.getByText("Done"));
    await user.click(screen.getByText("Save"));
    await waitFor(() => expect(saved().leaders[0].name).toBe("Home"), SAVED);
    changeOutside({ tiling: { inner: 20, shortcuts: { direct: { ...direct, "Alt+J": "cycle-layout" } } } });

    if (!screen.queryByText("Save Workspace shortcuts")) await user.click(layerRow());
    await waitFor(() => expect(tree().getByText("Cycle Workspace layout")).toBeInTheDocument(), SAVED);
    await user.click(screen.getByText("Save Workspace shortcuts"));
    await waitFor(() => expect(saved().tiling).toEqual({
      inner: 20, shortcuts: { direct: { "Alt+4": "workspace-switch Mail", "Super+8": "workspace-next --no-wrap", "Alt+J": "cycle-layout" } },
    }), SAVED);
    expect(screen.queryByText("Discard changes")).not.toBeInTheDocument();
  });

  it("say so when the same shortcut was changed somewhere else", async () => {
    resetSettings({ autosave: false });
    const user = userEvent.setup();
    const { saved, changeOutside } = mockWindow({ view: "leaders", leaders: [leader([])], workspaces: [workspace("Mail")], tiling: { shortcuts: { direct } } });
    render(<App />);
    await screen.findByLabelText("Keyboard map", {}, SAVED);
    await user.click(layerRow());
    await edit(user, "Last Workspace", "Next Workspace");
    const theirs = { shortcuts: { direct: { ...direct, "Super+8": "cycle-layout" } } };
    changeOutside({ tiling: theirs });
    expect(await screen.findByText(/were also changed somewhere else/, {}, SAVED)).toBeInTheDocument();
    expect(screen.getByText("Save Workspace shortcuts")).toBeDisabled();
    await user.click(screen.getByText("Discard changes"));
    expect(tree().getByText("Cycle Workspace layout")).toBeInTheDocument();
    expect(saved().tiling).toEqual(theirs);
  });
});

describe("Undo after the configuration is replaced", () => {
  const imported = applyBarRequest({ ...ownerSetup(), theme: "ember" }, {
    display: { id: HISENSE.id, widgets: [{ id: "clock", enabled: true }, { id: "volume", enabled: true }] },
  });
  const pages = () => within(screen.getByRole("navigation", { name: "Workspaces page" }));

  it("leaves the imported widgets alone, and still takes back a change of your own", async () => {
    const user = userEvent.setup();
    const { saved, changeOutside } = mockWindow();
    render(<App />);
    await screen.findByRole("navigation", { name: "Workspaces page" }, SAVED);
    await user.click(pages().getByRole("button", { name: /^Widgets/ }));
    const undoName = `Undo change on ${MACBOOK.name}`;
    await user.click(await screen.findByRole("button", { name: "Hide Memory" }));
    await user.click(screen.getByRole("button", { name: "Hide Battery" }));
    const memory = () => saved().bar.displays[0].widgets?.find(({ id }) => id === "memory")?.enabled;
    await user.click(await screen.findByRole("button", { name: undoName }));
    await user.click(await screen.findByRole("button", { name: undoName }));
    await waitFor(() => expect(memory()).toBeUndefined(), SAVED);

    await user.click(screen.getByRole("button", { name: "Hide Memory" }));
    expect(await screen.findByRole("button", { name: undoName })).toBeInTheDocument();
    changeOutside({ bar: { ...imported, displays: imported.displays.map((display) => ({ ...display, widgets: [{ id: "clock", enabled: true }] })) } });
    await waitFor(() => expect(screen.queryByRole("button", { name: undoName })).not.toBeInTheDocument(), SAVED);
  });

  it("leaves the imported theme alone", async () => {
    const user = userEvent.setup();
    const { saved, changeOutside } = mockWindow();
    render(<App />);
    await screen.findByRole("navigation", { name: "Workspaces page" }, SAVED);
    await user.click(pages().getByRole("button", { name: /^Themes/ }));
    await user.click((await screen.findAllByRole("radio", { name: /^Orchid/ }))[0]);
    expect(await screen.findByRole("button", { name: "Undo theme change" })).toBeInTheDocument();
    await waitFor(() => expect(saved().bar.theme).toBe("orchid"), SAVED);
    changeOutside({ bar: imported });
    await waitFor(() => expect(screen.queryByRole("button", { name: "Undo theme change" })).not.toBeInTheDocument(), SAVED);
    expect(saved().bar.theme).toBe("ember");
  });
});

describe("the zone editor opened from a display", () => {
  async function openEditor(user: UserEvent) {
    render(<App />);
    await user.click(await screen.findByRole("button", { name: new RegExp(`^${HISENSE.name}`) }, SAVED));
    await user.click(await screen.findByRole("button", { name: "Edit zones…" }));
    return within(screen.getByRole("dialog"));
  }

  it("changes only the Workspace you switched to", async () => {
    const user = userEvent.setup();
    const { saved } = mockWindow({ workspaces: [workspace("Code"), workspace("Plan")], tiling: { layout: "zones", zoneLayout: "thirds" } });
    const editor = await openEditor(user);
    await user.click(editor.getByRole("button", { name: /^Workspace, / }));
    await user.click(editor.getByRole("option", { name: "Plan" }));
    await user.click(editor.getByRole("button", { name: /^Display, / }));
    await user.click(editor.getByRole("option", { name: /Every display/i }));
    await user.click(editor.getByRole("radio", { name: "Halves" }));
    await user.click(editor.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(saved().workspaces[1].zoneLayout).toBe("halves"), SAVED);
    expect(saved().tiling.displays ?? []).toEqual([]);
  });

  it("still starts the display itself from Whole display", async () => {
    const user = userEvent.setup();
    const { saved } = mockWindow({ tiling: { layout: "zones", zoneLayout: "thirds" } });
    const editor = await openEditor(user);
    await user.click(editor.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(saved().tiling.displays).toEqual([{ id: HISENSE.id, zoneLayout: "whole" }]), SAVED);
  });
});

describe("Undo after leaving the Workspaces page", () => {
  const direct = { "Alt+1": "workspace-switch mail", "Alt+2": "workspace-switch code" };
  const openWorkspace = async (user: UserEvent, name: string) => user.click(await screen.findByRole("button", { name: new RegExp(`^${name}, Workspace \\d of`) }, SAVED));
  const undo = async (user: UserEvent) => user.click((await screen.findAllByRole("button", { name: "Undo" })).pop()!);
  async function leaveAndSaveSomething(user: UserEvent, saved: () => { textScale: number }) {
    await open(user, "Leader Cuts");
    fireEvent.keyDown(document.body, { key: "=", code: "Equal", metaKey: true });
    await waitFor(() => expect(saved().textScale).toBe(115), SAVED);
  }
  async function removeCode(user: UserEvent) {
    await openWorkspace(user, "Code");
    await user.click(screen.getByRole("button", { name: "More actions for Code" }));
    await user.click(screen.getByRole("menuitem", { name: /Remove/ }));
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Remove Code" }));
  }

  it("brings back a removed Workspace with its keys and actions", async () => {
    const user = userEvent.setup();
    const code = workspace("Code", { color: "#3355ff", layout: "accordion", enter: [{ command: "one" }] });
    const { saved } = mockWindow({ workspaces: [workspace("Mail"), code], tiling: { shortcuts: { direct } } });
    render(<App />);
    await removeCode(user);
    await waitFor(() => expect(saved().workspaces).toHaveLength(1), SAVED);
    expect(saved().tiling.shortcuts?.direct).toEqual({ "Alt+1": "workspace-switch mail" });
    await leaveAndSaveSomething(user, saved);
    await undo(user);
    await waitFor(() => expect(saved().workspaces[1]).toMatchObject({ name: "Code", color: "#3355ff", layout: "accordion", enter: [{ command: "one" }] }), SAVED);
    await waitFor(() => expect(Object.keys(saved().tiling.shortcuts?.direct ?? {})).toEqual(["Alt+1", "Alt+2"]), SAVED);
  });

  it("says why when it can't undo", async () => {
    const user = userEvent.setup();
    const { saved, changeOutside } = mockWindow({ workspaces: [workspace("Mail"), workspace("Code")] });
    render(<App />);
    await removeCode(user);
    await waitFor(() => expect(saved().workspaces).toHaveLength(1), SAVED);
    await open(user, "Leader Cuts");
    changeOutside({ workspaces: [...saved().workspaces, workspace("Code", { id: "other" })] });
    await undo(user);
    expect(await screen.findByText(/^Couldn’t undo that\. That Workspace name is already used/)).toBeInTheDocument();
  });

  it("puts a removed action back in a Workspace renamed since", async () => {
    const user = userEvent.setup();
    const { saved, changeOutside } = mockWindow({ workspaces: [workspace("Mail", { enter: [{ command: "one" }, { command: "two" }] })] });
    render(<App />);
    await openWorkspace(user, "Mail");
    await user.click(screen.getAllByRole("button", { name: /^Remove Run/ })[0]);
    await waitFor(() => expect(saved().workspaces[0].enter).toEqual([{ command: "two" }]), SAVED);
    await open(user, "Leader Cuts");
    changeOutside({ workspaces: [{ ...saved().workspaces[0], name: "Post" }] });
    await undo(user);
    await waitFor(() => expect(saved().workspaces[0]).toMatchObject({ name: "Post", enter: [{ command: "one" }, { command: "two" }] }), SAVED);
  });

  it("puts the keys back after Reset keys, and keeps a gap changed since", async () => {
    const user = userEvent.setup();
    const before = { shortcuts: { direct: { "Control+Alt+F9": "cycle-layout" } } };
    const { saved, changeOutside } = mockWindow({ workspaces: [workspace("Mail")], tiling: before });
    render(<App />);
    await user.click(await screen.findByRole("button", { name: /^Keys/ }, SAVED));
    await user.click(screen.getByRole("button", { name: /^Reset keys/ }));
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Reset keys" }));
    await waitFor(() => expect(saved().tiling.shortcuts?.direct).not.toEqual(before.shortcuts.direct), SAVED);
    await open(user, "Leader Cuts");
    changeOutside({ tiling: { ...saved().tiling, inner: 20 } });
    await undo(user);
    await waitFor(() => expect(saved().tiling).toMatchObject({ inner: 20, shortcuts: before.shortcuts }), SAVED);
  });

  it("takes back only the first of two changes to zones", async () => {
    const user = userEvent.setup();
    const { saved, changeOutside } = mockWindow({ workspaces: [workspace("Mail", { layout: "zones" }), workspace("Code")], tiling: { layout: "zones" } });
    render(<App />);
    await openWorkspace(user, "Mail");
    await user.click(screen.getByRole("button", { name: /^Edit zones/ }));
    const editor = within(screen.getByRole("dialog"));
    await user.click(editor.getByRole("radio", { name: "Thirds" }));
    await user.click(editor.getByRole("switch", { name: "Own spacing for this layout" }));
    await user.click(editor.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(saved().tiling.zoneLayouts).toHaveLength(1), SAVED);
    const made = saved().tiling.zoneLayouts![0];
    changeOutside({ workspaces: saved().workspaces.map((row) => row.name === "Code" ? { ...row, zoneLayout: made.id } : row) });
    await undo(user);
    await waitFor(() => expect(saved().workspaces[0].zoneLayout).toBeNull(), SAVED);
    expect(saved().workspaces[1].zoneLayout).toBe(made.id);
    expect(saved().tiling.zoneLayouts).toEqual([made]);
  });
});
