import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { replaceText } from "../test/replaceText";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext, type Host } from "../app/platform";
import { newShellCommand, type Action, type Platform, type Target } from "../runtime/types";
import { mockCommands } from "../test/mockCommands";
import { forgetInstalledApps } from "./apps";
import type { Health } from "./health";
import Items from "./Items";

const OFF: Target = { type: "unavailable" };

function action(id: string, label: string, targets: Partial<Record<Platform, Target>>): Action {
  return { id, label, targets: { macos: OFF, windows: OFF, linux: OFF, ...targets } };
}

const figma = action("figma", "Figma", { macos: { type: "app", app: { kind: "bundleId", id: "com.figma.Desktop" } } });
const notes = action("notes", "Notes", {
  macos: { type: "folder", path: "~/Notes" },
  windows: { type: "folder", path: "C:\\Notes" },
  linux: { type: "folder", path: "~/Notes" },
});
const docs = action("docs", "Docs", { macos: { type: "url", url: "https://example.com" } });
const ready: Health = { kind: "ok", text: "Ready" };

interface HarnessProps {
  initial: Action[];
  health?: (item: Action) => Health;
  host?: Host;
  onChange?: (items: Action[], options?: { quiet?: boolean }) => void;
  onRemove?: (item: Action) => void;
  rerunOnSwitch?: string[];
  onToggleRerun?: (itemId: string, enabled: boolean) => void;
  empty?: string;
}

function Harness({ initial, health = () => ready, host = { platform: "macos", wayland: false }, onChange, onRemove = () => {}, rerunOnSwitch, onToggleRerun, empty }: HarnessProps) {
  const [items, setItems] = useState(initial);
  return (
    <HostContext.Provider value={host}>
      <Items
        items={items}
        health={health}
        empty={empty}
        onRemove={onRemove}
        rerunOnSwitch={rerunOnSwitch}
        onToggleRerun={onToggleRerun}
        onChange={(next, options) => {
          setItems(next);
          onChange?.(next, options);
        }}
      />
    </HostContext.Provider>
  );
}

function rowLabels(): string[] {
  const list = screen.getByRole("list", { name: "Things to open" });
  return within(list).getAllByRole("listitem").map((row) => row.querySelector("b")?.textContent ?? "");
}

beforeEach(() => {
  forgetInstalledApps();
});

describe("Items", () => {
  it("says how to add something when the list is empty", () => {
    const { unmount } = render(<Harness initial={[]} />);
    expect(screen.getByText("Nothing here yet. Choose Add to pick an app, folder, website or command.")).toBeInTheDocument();
    unmount();
    render(<Harness initial={[]} empty="No apps yet." />);
    expect(screen.getByText("No apps yet.")).toBeInTheDocument();
  });

  it("shows each item's summary and health", () => {
    const health = (item: Action): Health =>
      item.id === "figma" ? { kind: "missing", text: "Not installed on this Mac" } : item.id === "docs" ? { kind: "off", text: "Not set up on macOS" } : ready;
    render(<Harness initial={[figma, notes, action("docs", "Docs", {})]} health={health} />);
    expect(screen.getByText("com.figma.Desktop")).toBeInTheDocument();
    expect(screen.getByText("~/Notes")).toBeInTheDocument();
    expect(screen.getByText("Not set up on macOS")).toBeInTheDocument();
    expect(screen.getByText("Not installed on this Mac")).toBeInTheDocument();
    expect(screen.getByText("Ready")).toBeInTheDocument();
    expect(screen.getByText("Skipped here")).toBeInTheDocument();
    expect(screen.getByText("Not set up on macOS, so it's skipped here.")).toBeInTheDocument();
  });

  it("moves an item with the arrow keys on its grip and announces where it went", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness initial={[figma, notes, docs]} onChange={onChange} />);

    screen.getByRole("button", { name: "Move Figma. Use the arrow keys." }).focus();
    await user.keyboard("{ArrowDown}");
    expect(rowLabels()).toEqual(["Notes", "Figma", "Docs"]);
    expect(screen.getByRole("status")).toHaveTextContent("Figma moved to position 2 of 3.");

    screen.getByRole("button", { name: "Move Docs. Use the arrow keys." }).focus();
    await user.keyboard("{ArrowUp}");
    expect(rowLabels()).toEqual(["Notes", "Docs", "Figma"]);
    expect(screen.getByRole("status")).toHaveTextContent("Docs moved to position 2 of 3.");
    expect(onChange).toHaveBeenCalledTimes(2);
  });

  it("does not move past either end or on other keys", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness initial={[figma, notes]} onChange={onChange} />);
    screen.getByRole("button", { name: "Move Figma. Use the arrow keys." }).focus();
    await user.keyboard("{ArrowUp}");
    screen.getByRole("button", { name: "Move Notes. Use the arrow keys." }).focus();
    await user.keyboard("{ArrowDown}");
    screen.getByRole("button", { name: "Move Notes. Use the arrow keys." }).focus();
    await user.keyboard("{Enter}");
    expect(onChange).not.toHaveBeenCalled();
    expect(rowLabels()).toEqual(["Figma", "Notes"]);
  });

  it("drags an item to a new place with the pointer", () => {
    const onChange = vi.fn();
    render(<Harness initial={[figma, notes, docs]} onChange={onChange} />);
    const rows = screen.getByRole("list", { name: "Things to open" }).querySelectorAll<HTMLElement>(":scope > [data-k]");
    rows.forEach((row) => {
      Object.defineProperties(row, { offsetTop: { get: () => [...row.parentElement!.children].indexOf(row) * 40 }, offsetHeight: { value: 40 } });
    });
    const grip = screen.getByRole("button", { name: "Move Figma. Use the arrow keys." });

    fireEvent.pointerDown(grip, { button: 0, pointerId: 1 });
    expect(grip.closest("li")).toHaveClass("dragging");
    fireEvent.pointerMove(grip, { clientY: 70 });
    expect(rowLabels()).toEqual(["Notes", "Figma", "Docs"]);
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.pointerUp(grip);

    expect(onChange).toHaveBeenCalledWith([notes, figma, docs], undefined);
    expect(screen.getByRole("button", { name: "Move Figma. Use the arrow keys." }).closest("li")).not.toHaveClass("dragging");
  });

  it("drags past the last row to the end, and changes nothing when dropped in place", () => {
    const onChange = vi.fn();
    render(<Harness initial={[figma, notes]} onChange={onChange} />);
    const rows = screen.getByRole("list", { name: "Things to open" }).querySelectorAll<HTMLElement>(":scope > [data-k]");
    rows.forEach((row) => {
      Object.defineProperties(row, { offsetTop: { get: () => [...row.parentElement!.children].indexOf(row) * 40 }, offsetHeight: { value: 40 } });
    });
    const grip = screen.getByRole("button", { name: "Move Figma. Use the arrow keys." });

    fireEvent.pointerMove(grip, { clientY: 500 });
    fireEvent.pointerUp(grip);
    fireEvent.pointerDown(grip, { button: 2 });
    fireEvent.pointerMove(grip, { clientY: 500 });
    expect(rowLabels()).toEqual(["Figma", "Notes"]);

    fireEvent.pointerDown(grip, { button: 0 });
    fireEvent.pointerMove(grip, { clientY: 500 });
    expect(rowLabels()).toEqual(["Notes", "Figma"]);
    fireEvent.pointerMove(grip, { clientY: 5 });
    expect(rowLabels()).toEqual(["Figma", "Notes"]);
    fireEvent.pointerCancel(grip);
    expect(onChange).not.toHaveBeenCalled();
  });

  it("removes an item", async () => {
    const user = userEvent.setup();
    const onRemove = vi.fn();
    render(<Harness initial={[figma, notes]} onRemove={onRemove} />);
    await user.click(screen.getByRole("button", { name: "Remove Notes" }));
    expect(onRemove).toHaveBeenCalledWith(notes);
  });

  it("marks an emptied Name field and says what it needs", async () => {
    const user = userEvent.setup();
    render(<Harness initial={[notes]} />);
    await user.click(screen.getByRole("button", { name: "Edit Notes" }));
    const name = screen.getByLabelText("Name");
    await user.clear(name);
    expect(name).toHaveAttribute("aria-invalid", "true");
    expect(name).toHaveAccessibleDescription("Give it a name.");
  });

  it("edits this computer's target and renames the item quietly", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness initial={[notes, docs]} onChange={onChange} />);
    await user.click(screen.getByRole("button", { name: "Edit Notes" }));
    expect(screen.queryByRole("button", { name: /Other computers/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Done editing Notes" }));

    const toggle = screen.getByRole("button", { name: "Edit Docs" });
    expect(toggle).toHaveTextContent("Edit");
    expect(toggle).toHaveAttribute("aria-expanded", "false");

    await user.click(toggle);
    const done = screen.getByRole("button", { name: "Done editing Docs" });
    expect(done).toHaveAttribute("aria-expanded", "true");
    expect(done).toHaveTextContent("Done");
    expect(screen.getByLabelText("macOS (this computer)")).toHaveTextContent("Website");
    expect(screen.queryByLabelText("Windows")).not.toBeInTheDocument();
    expect(screen.queryByLabelText("Linux")).not.toBeInTheDocument();

    await replaceText(user, screen.getByLabelText("Name"), "Team docs");
    expect(onChange).toHaveBeenLastCalledWith([notes, { ...docs, label: "Team docs" }], { quiet: true });

    await user.click(screen.getByRole("button", { name: "Done editing Team docs" }));
    expect(screen.queryByLabelText("Name")).not.toBeInTheDocument();
  });

  it("sets up an item that is skipped here", async () => {
    const user = userEvent.setup();
    render(<Harness initial={[action("docs", "Docs", {})]} health={() => ({ kind: "off", text: "Not set up on macOS" })} />);
    await user.click(screen.getByRole("button", { name: "Set it up" }));
    expect(screen.queryByRole("button", { name: "Set it up" })).not.toBeInTheDocument();
    expect(screen.getByLabelText("macOS (this computer)")).toHaveTextContent("Not set up");
  });

  it("offers another app when this one isn't installed", async () => {
    const user = userEvent.setup();
    const calls = mockCommands({
      workspace_request: ({ request }) => {
        if (request.kind !== "apps") throw new Error(`unexpected ${request.kind}`);
        return [{ name: "Sketch", app: { kind: "bundleId", id: "com.bohemiancoding.sketch3" } }];
      },
    });
    const onChange = vi.fn();
    render(<Harness initial={[figma]} onChange={onChange} health={() => ({ kind: "missing", text: "Not installed on this Mac" })} />);
    expect(screen.getByText("Figma isn't installed on this Mac. Nimble skips it when you launch.")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Choose another app" }));
    expect(screen.queryByText(/isn't installed/)).not.toBeInTheDocument();
    expect(screen.getByText("Choose another app")).toBeInTheDocument();
    await user.click(await screen.findByText("Sketch"));

    expect(onChange).toHaveBeenCalledWith(
      [{ ...figma, label: "Sketch", targets: { ...figma.targets, macos: { type: "app", app: { kind: "bundleId", id: "com.bohemiancoding.sketch3" } } } }],
      { quiet: false },
    );
    expect(screen.queryByLabelText("Search apps")).not.toBeInTheDocument();
    expect(calls.map(({ payload }) => payload)).toContainEqual({ request: { kind: "apps" } });
  });

  it("closes the app picker, and removes the missing app from its warning", async () => {
    const user = userEvent.setup();
    mockCommands({ workspace_request: () => [] });
    const onRemove = vi.fn();
    render(<Harness initial={[figma]} onRemove={onRemove} health={() => ({ kind: "missing", text: "Not installed on this Mac" })} />);
    await user.click(screen.getByRole("button", { name: "Choose another app" }));
    await screen.findByText("Nimble couldn't list the apps here. Enter an app ID by hand.");
    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.getByText("Figma isn't installed on this Mac. Nimble skips it when you launch.")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Remove" }));
    expect(onRemove).toHaveBeenCalledWith(figma);
  });

  it("closes the app picker, and only the picker, with Escape", async () => {
    const user = userEvent.setup();
    mockCommands({ workspace_request: () => [] });
    const outside = vi.fn();
    render(<div onKeyDown={outside}><Harness initial={[figma]} health={() => ({ kind: "missing", text: "Not installed on this Mac" })} /></div>);
    await user.click(screen.getByRole("button", { name: "Choose another app" }));
    await screen.findByText("Nimble couldn't list the apps here. Enter an app ID by hand.");
    expect(screen.getByLabelText("Search apps")).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByLabelText("Search apps")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Choose another app" })).toHaveFocus();
    expect(screen.getByText("Figma isn't installed on this Mac. Nimble skips it when you launch.")).toBeInTheDocument();
    expect(outside).not.toHaveBeenCalled();
  });

  it("uses this computer's name and platform from the host", async () => {
    const user = userEvent.setup();
    const app = action("code", "Code", { windows: { type: "app", app: { kind: "exe", path: "C:\\Code.exe" } } });
    render(<Harness initial={[app]} host={{ platform: "windows", wayland: false }} health={() => ({ kind: "missing", text: "Not installed on this PC" })} />);
    expect(screen.getByText("Code isn't installed on this PC. Nimble skips it when you launch.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Edit Code" }));
    expect(screen.getByLabelText("Windows (this computer)")).toHaveTextContent("App");
    expect(screen.queryByRole("button", { name: /Other computers/ })).not.toBeInTheDocument();
  });

  it("shows a command as ready to run, with nothing to trust", () => {
    const command = newShellCommand("make dev");
    const calls = mockCommands({});
    render(<Harness initial={[action("dev", "Dev server", { macos: { type: "command", command: { ...command, cwd: "~/app" } } })]} />);
    expect(screen.getByText("make dev · in ~/app")).toBeInTheDocument();
    expect(screen.getByText("Ready")).toBeInTheDocument();
    expect(screen.queryByRole("switch", { name: "Trust this command" })).not.toBeInTheDocument();
    expect(calls).toEqual([]);
  });

  it("shows the switch rerun toggle and badge for non-app items only", async () => {
    const user = userEvent.setup();
    const onToggleRerun = vi.fn();
    render(<Harness initial={[figma, docs]} rerunOnSwitch={["docs"]} onToggleRerun={onToggleRerun} />);
    expect(screen.getByText("Reruns on Switch")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Edit Figma" }));
    expect(screen.queryByRole("checkbox", { name: "Run again on Switch" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Edit Docs" }));
    const checkbox = screen.getByRole("checkbox", { name: "Run again on Switch" });
    expect(checkbox).toBeChecked();
    await user.click(checkbox);
    expect(onToggleRerun).toHaveBeenCalledWith("docs", false);
  });

  it("moves focus to the next item's Remove after removing one", async () => {
    const user = userEvent.setup();
    function Removable() {
      const [items, setItems] = useState([figma, notes, docs]);
      return <Items items={items} health={() => ready} onChange={setItems} onRemove={(item) => setItems(items.filter(({ id }) => id !== item.id))} />;
    }
    render(<Removable />);
    await user.click(screen.getByRole("button", { name: "Remove Notes" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Remove Docs" })).toHaveFocus());
    await user.click(screen.getByRole("button", { name: "Remove Docs" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Remove Figma" })).toHaveFocus());
  });
});
