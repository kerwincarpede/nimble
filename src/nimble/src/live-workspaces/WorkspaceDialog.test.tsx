import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { HostContext } from "../app/platform";
import type { Platform } from "../runtime/types";
import type { WorkspaceSnapshot } from "./api";
import WorkspaceDialog, { type WorkspaceDialogue } from "./WorkspaceDialog";
import { WorkspaceLinks } from "./WorkspaceDetail";
import { bindKey, chordsFor, freeDigits } from "./keyBindings";

const snapshot: WorkspaceSnapshot = {
  folder: "/n", revision: "r1", problem: null, notice: null, upgraded: false, upgradeError: null, benches: [], overlay: "",
  workspaces: [{ name: "Code", color: null, displays: [], enter: [], leave: [], keys: [], benches: [], commands: [] }],
  tiling: { shortcuts: { direct: { "Alt+1": "workspace-switch Code", "Alt+Shift+1": "workspace-send Code" } } }, leaderKeys: [],
  status: { ownership: "manager", displays: [
    { id: "B", name: "Built-in", primary: true, workArea: { x: 0, y: 0, width: 1512, height: 945 } },
    { id: "D", name: "DELL", primary: false, workArea: { x: 1512, y: 0, width: 1080, height: 1920 } },
  ] },
};

function open(dialogue: WorkspaceDialogue = { kind: "create" }, platform: Platform = "macos", base: WorkspaceSnapshot = snapshot) {
  const onSave = vi.fn();
  const onKeys = vi.fn();
  const onClose = vi.fn();
  render(<HostContext.Provider value={{ platform, wayland: false }}>
    <WorkspaceDialog dialogue={dialogue} snapshot={base} saving={false} error={null} onSave={onSave} onKeys={onKeys} onClose={onClose}
      onReload={vi.fn()} onRecover={vi.fn()} />
  </HostContext.Provider>);
  const dialog = screen.getByRole("dialog", { name: "New Workspace" });
  return { onSave, onKeys, onClose, dialog, name: within(dialog).getByRole("textbox", { name: "Name" }) };
}

describe("New Workspace", () => {
  it("fills in the next free number on one screen", async () => {
    const user = userEvent.setup();
    const { onSave, onKeys, name } = open();
    expect(screen.getByRole("button", { name: "1, in use" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "2" })).toHaveAttribute("aria-pressed", "true");
    await user.type(name, "Mail");
    await user.keyboard("{Enter}");
    expect(onSave).toHaveBeenCalledWith({ kind: "create", name: "Mail", color: null, displays: [], position: 1 });
    expect(onKeys).toHaveBeenCalledWith("Mail", "2");
  });

  it("waits for an input method to finish before Enter creates", async () => {
    const user = userEvent.setup();
    const { onSave, name } = open();
    await user.type(name, "Mail");
    fireEvent.keyDown(name, { key: "Enter", isComposing: true });
    expect(onSave).not.toHaveBeenCalled();
    fireEvent.keyDown(name, { key: "Enter" });
    expect(onSave).toHaveBeenCalledOnce();
  });

  it("uses the label's key when it is free", async () => {
    const user = userEvent.setup();
    const { onSave, onKeys, name } = open({ kind: "create" }, "macos", { ...snapshot, tiling: { shortcuts: { direct: { "Alt+1": "workspace-switch Code", "Alt+J": "cycle-layout" } } } });
    await user.type(name, "Terminal");
    await user.type(screen.getByRole("textbox", { name: "Label" }), "t");
    expect(screen.getByRole("button", { name: "T" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByText("⌥T switches to it; ⌥⇧T sends the front window there.")).toBeVisible();
    await user.keyboard("{Enter}");
    expect(onSave).toHaveBeenCalledWith({ kind: "create", name: "Terminal", label: "T", color: null, displays: [], position: 1 });
    expect(onKeys).toHaveBeenCalledWith("Terminal", "T");
  });

  it("names what uses the label's key and suggests the next free number", async () => {
    const user = userEvent.setup();
    const base = { ...snapshot, workspaces: [{ ...snapshot.workspaces[0], label: "C" }], tiling: { shortcuts: { direct: { "Alt+1": "workspace-switch Code", "Alt+T": "toggle-layout", "Alt+J": "cycle-layout" } } } };
    const { onSave, onKeys, name } = open({ kind: "create" }, "macos", base);
    await user.type(name, "Terminal");
    const label = screen.getByRole("textbox", { name: "Label" });
    await user.type(label, "c");
    expect(screen.getByRole("alert")).toHaveTextContent("Code already uses C.");
    expect(screen.getByRole("button", { name: "Create" })).toBeDisabled();
    await user.clear(label);
    await user.type(label, "t");
    expect(screen.getByText("⌥T already switches between Tiles and Accordion. Use ⌥2 instead, or choose another number.")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Create" }));
    expect(onSave).toHaveBeenCalledWith(expect.objectContaining({ label: "T" }));
    expect(onKeys).toHaveBeenCalledWith("Terminal", "2");
  });

  it("goes step by step through the display cards and one keyboard", async () => {
    const user = userEvent.setup();
    const { onSave, onKeys, name } = open({ kind: "create" });
    await user.click(screen.getByRole("button", { name: "Step by step…" }));
    expect(screen.getByText("Step 1 of 3 · Name")).toBeInTheDocument();
    expect(name).toHaveFocus();
    expect(screen.queryByLabelText("Place it")).toBeNull();
    expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();
    await user.type(name, "Design");
    await user.keyboard("{Enter}");
    expect(screen.getByText("Step 2 of 3 · Display and place")).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /Main display/ })).toHaveFocus();
    expect(screen.getByRole("combobox", { name: "Place it" })).toHaveTextContent("At the end");
    await user.click(screen.getByRole("radio", { name: /DELL/ }));
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveValue("Design");
    await user.click(screen.getByRole("button", { name: "Next" }));
    await user.click(screen.getByRole("button", { name: "Next" }));
    expect(screen.getByText("Step 3 of 3 · Keys")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "5" }));
    expect(screen.getByRole("button", { name: "5" })).toHaveAttribute("aria-pressed", "true");
    await user.click(screen.getByRole("checkbox", { name: "No keys for now" }));
    expect(onSave).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Create" }));
    expect(onSave).toHaveBeenCalledWith({ kind: "create", name: "Design", color: null, displays: ["DELL"], position: 1 });
    expect(onKeys).not.toHaveBeenCalled();
  });

  it("goes back to one page from the first step, keeping what was typed", async () => {
    const user = userEvent.setup();
    const { name } = open();
    await user.click(screen.getByRole("button", { name: "Step by step…" }));
    await user.type(name, "Notes");
    await user.click(screen.getByRole("button", { name: "All on one page" }));
    expect(screen.queryByText(/Step 1 of/)).toBeNull();
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveValue("Notes");
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
    expect(screen.getByRole("button", { name: "1, in use" })).toHaveAttribute("title", "In use");
  });

  it("suggests names that aren't taken and offers key 0", async () => {
    const user = userEvent.setup();
    const { name } = open();
    const suggested = within(screen.getByRole("group", { name: "Suggested names" }));
    expect(suggested.queryByRole("button", { name: "Code" })).toBeNull();
    await user.click(suggested.getByRole("button", { name: "Web" }));
    expect(name).toHaveValue("Web");
    expect(screen.queryByRole("group", { name: "Suggested names" })).toBeNull();
    expect(screen.getByRole("button", { name: "0" })).toBeEnabled();
  });

  it("creates nothing on Cancel", async () => {
    const user = userEvent.setup();
    const { onSave, onClose } = open({ kind: "create" });
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onClose).toHaveBeenCalled();
    expect(onSave).not.toHaveBeenCalled();
  });

  it("leaves keys out on Windows and Linux", async () => {
    const user = userEvent.setup();
    const { onSave, onKeys, name } = open({ kind: "create" }, "windows");
    expect(screen.queryByRole("group", { name: "Keys" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Step by step…" }));
    await user.type(name, "Mail");
    await user.keyboard("{Enter}");
    await user.click(screen.getByRole("button", { name: "Create" }));
    expect(onSave).toHaveBeenCalled();
    expect(onKeys).not.toHaveBeenCalled();
  });
});

describe("New Workspace keys", () => {
  it("names the keys the way Windows labels them", () => {
    open({ kind: "create" }, "windows", { ...snapshot, status: { ...snapshot.status, capabilities: { automation: true } } });
    expect(screen.getByText("Alt+2 switches to it; Alt+Shift+2 sends the front window there.")).toBeInTheDocument();
  });

  it("names the keys the way a Mac labels them", () => {
    open();
    expect(screen.getByText("⌥2 switches to it; ⌥⇧2 sends the front window there.")).toBeInTheDocument();
  });
});

describe("Remove Workspace", () => {
  it("marks Remove as destructive like the app's other confirmations", () => {
    render(<WorkspaceDialog dialogue={{ kind: "remove", row: snapshot.workspaces[0] }} snapshot={snapshot} saving={false} error={null}
      onSave={vi.fn()} onClose={vi.fn()} onReload={vi.fn()} onRecover={vi.fn()} />);
    expect(screen.getByRole("button", { name: "Remove Code" })).toHaveClass("btn", "danger");
  });
});

describe("Rename Workspace", () => {
  it("goes back from the summary to change the name", async () => {
    const user = userEvent.setup();
    const onSave = vi.fn();
    render(<WorkspaceDialog dialogue={{ kind: "rename", row: snapshot.workspaces[0] }} snapshot={snapshot} saving={false} error={null}
      onSave={onSave} onClose={vi.fn()} onReload={vi.fn()} onRecover={vi.fn()} />);
    const name = screen.getByRole("textbox", { name: "Name" });
    await user.clear(name);
    await user.type(name, "Cdoe{Enter}");
    expect(screen.getByRole("heading", { name: "Code → Cdoe" })).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveFocus();
    await user.clear(screen.getByRole("textbox", { name: "Name" }));
    await user.type(screen.getByRole("textbox", { name: "Name" }), "Coding{Enter}");
    await user.click(screen.getByRole("button", { name: "Rename" }));
    expect(onSave).toHaveBeenCalledWith({ kind: "rename", name: "Code", target: "Coding" });
  });
});

describe("Workspace links", () => {
  it("counts one Bench placement without a plural", () => {
    render(<WorkspaceLinks row={{ ...snapshot.workspaces[0], benches: [{ name: "Morning", landing: false, placements: 1 }] }} />);
    expect(screen.getByRole("listitem")).toHaveTextContent(/^Bench Morning · 1 placement$/);
  });
});

describe("a gesture that opens a Workspace", () => {
  it("is named as a gesture", () => {
    render(<WorkspaceLinks row={{ ...snapshot.workspaces[0], benches: [], keys: [{ chord: "Alt+Button4", scope: "gesture", command: "workspace code" }] }} />);
    expect(screen.getByRole("listitem")).toHaveTextContent(/Back button/);
  });
});

describe("free digits", () => {
  it("skips digits in use and binds both keys", () => {
    expect(freeDigits(snapshot.tiling, [], "macos")[0]).toBe("2");
    const bound = bindKey(null, "Mail", "3", "macos");
    expect(chordsFor(bound, { kind: "switch", workspace: "Mail" })).toEqual(["Alt+3"]);
    expect(chordsFor(bound, { kind: "send", workspace: "Mail" })).toEqual(["Alt+Shift+3"]);
    expect(freeDigits(bound, [], "macos")).not.toContain("3");
  });
});
