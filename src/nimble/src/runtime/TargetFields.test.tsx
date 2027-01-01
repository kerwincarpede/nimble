import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { choose } from "../test/choose";
import { replaceText } from "../test/replaceText";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext } from "../app/platform";
import { mockCommands, type CommandHandlers } from "../test/mockCommands";
import { forgetInstalledApps } from "../workspace/apps";
import type { InstalledApp } from "../workspace/api";
import { AppPicker, AppTile, CommandFields, FolderInput, TargetFields } from "./TargetFields";
import { blankTarget, newShellCommand, type CommandSpec, type Platform, type Target } from "./types";

const APPS: InstalledApp[] = [
  { name: "Figma", app: { kind: "bundleId", id: "com.figma.Desktop" } },
  { name: "Slack", app: { kind: "bundleId", id: "com.tinyspeck.slackmacgap" } },
  { name: "Visual Studio Code", app: { kind: "bundleId", id: "com.microsoft.VSCode" } },
];

function backend(extra: CommandHandlers = {}, apps: InstalledApp[] | Error = APPS) {
  return mockCommands({
    workspace_request: ({ request }) => {
      if (request.kind !== "apps") throw new Error(`Unexpected ${request.kind}`);
      if (apps instanceof Error) throw apps;
      return apps;
    },
    runtime_request: ({ request }) => {
      if (request.kind === "pickFolder") return "/Users/me/Projects";
      throw new Error(`Unexpected ${request.kind}`);
    },
    ...extra,
  });
}

function requests(calls: ReturnType<typeof mockCommands>, kind: string) {
  return calls
    .map((call) => (call.payload as { request?: { kind: string } } | undefined)?.request)
    .filter((request) => request?.kind === kind);
}

async function appButton(name: string): Promise<HTMLButtonElement> {
  const list = screen.getByRole("listbox", { name: "Installed apps" });
  const button = (await within(list).findByText(name)).closest("button");
  if (!button) throw new Error(`No button for ${name}`);
  return button;
}

beforeEach(() => {
  forgetInstalledApps();
});

describe("AppTile", () => {
  it("shows the app's initials at the asked size", () => {
    const { container } = render(<AppTile name="Visual Studio Code" size={40} />);
    const tile = container.querySelector<HTMLElement>(".tile");
    expect(tile).toHaveTextContent("VS");
    expect(tile?.style.width).toBe("40px");
    expect(tile?.style.fontSize).toBe("18px");
  });
});

describe("AppPicker", () => {
  it("lists installed apps, filters them and picks one", async () => {
    const user = userEvent.setup();
    backend();
    const onPick = vi.fn();
    render(<AppPicker platform="macos" title="Choose an app" onPick={onPick} onClose={() => {}} />);
    expect(screen.getByText("Looking for apps…")).toBeInTheDocument();
    expect(await appButton("Figma")).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Search apps" })).toHaveAttribute("placeholder", "Search apps on this Mac");

    await replaceText(user, screen.getByRole("combobox", { name: "Search apps" }), "sla");
    expect(within(screen.getByRole("listbox", { name: "Installed apps" })).queryByText("Figma")).not.toBeInTheDocument();
    await user.click(await appButton("Slack"));
    expect(onPick).toHaveBeenCalledWith("Slack", { kind: "bundleId", id: "com.tinyspeck.slackmacgap" });
  });

  it("gives an app's arguments with it, and lists its program once where they cannot be kept", async () => {
    const user = userEvent.setup();
    const app = { kind: "exe", path: "C:\\Windows\\System32\\cmd.exe" } as const;
    backend({}, [{ name: "Anaconda Prompt", app, args: ["/K", "activate"] }, { name: "Command Prompt", app }]);
    const onPick = vi.fn();
    const { rerender } = render(<AppPicker platform="windows" title="Pick" onPick={onPick} onClose={() => {}} />);
    await user.click(await appButton("Anaconda Prompt"));
    expect(onPick).toHaveBeenCalledWith("Anaconda Prompt", app, ["/K", "activate"]);
    rerender(<AppPicker platform="windows" title="Pick" programs onPick={onPick} onClose={() => {}} />);
    expect(await appButton("Command Prompt")).toBeInTheDocument();
    expect(screen.queryByText("Anaconda Prompt")).not.toBeInTheDocument();
  });

  it("finds an app by the name macOS shows or the name of its file", async () => {
    const user = userEvent.setup();
    backend({}, [...APPS, { name: "Notizen", fileName: "Notes", app: { kind: "bundleId", id: "com.apple.Notes" } }]);
    render(<AppPicker platform="macos" title="Choose an app" onPick={() => {}} onClose={() => {}} />);
    await appButton("Figma");
    for (const query of ["notiz", "notes"]) {
      await replaceText(user, screen.getByRole("combobox", { name: "Search apps" }), query);
      expect(await appButton("Notizen")).toBeInTheDocument();
      expect(screen.queryByText("Figma")).not.toBeInTheDocument();
    }
  });

  it("scrolls itself into view and shows each app's full name on hover", async () => {
    backend();
    const scroll = vi.fn();
    HTMLElement.prototype.scrollIntoView = scroll;
    render(<AppPicker platform="macos" title="Choose an app" onPick={() => {}} onClose={() => {}} />);
    const code = await appButton("Visual Studio Code");
    expect(scroll).toHaveBeenCalledWith({ block: "nearest" });
    expect(code).toHaveAttribute("title", "Visual Studio Code · com.microsoft.VSCode");
  });

  it("names the highlighted app to screen readers as the arrow keys move", async () => {
    const user = userEvent.setup();
    backend();
    const onPick = vi.fn();
    render(<AppPicker platform="macos" title="Choose an app" onPick={onPick} onClose={() => {}} />);
    await appButton("Figma");
    const search = screen.getByRole("combobox", { name: "Search apps" });
    const list = screen.getByRole("listbox", { name: "Installed apps" });
    expect(search).toHaveAttribute("aria-expanded", "true");
    expect(search).toHaveAttribute("aria-controls", list.id);
    await user.type(search, "{ArrowDown}{ArrowDown}");
    const slack = within(list).getByRole("option", { name: "Slack", selected: true });
    expect(search).toHaveAttribute("aria-activedescendant", slack.id);
    await user.keyboard("{Enter}");
    expect(onPick).toHaveBeenCalledWith("Slack", { kind: "bundleId", id: "com.tinyspeck.slackmacgap" });
  });

  it("says when nothing matches the search", async () => {
    const user = userEvent.setup();
    backend();
    render(<AppPicker platform="macos" title="Choose an app" onPick={() => {}} onClose={() => {}} />);
    await appButton("Figma");
    await replaceText(user, screen.getByRole("combobox", { name: "Search apps" }), "zzz");
    expect(screen.getByText("No installed app matches “zzz”. Check the spelling, or enter its ID by hand.")).toBeInTheDocument();
  });

  it("marks apps already in the list as added", async () => {
    backend();
    render(
      <AppPicker platform="macos" title="Choose an app" taken={[{ app: { kind: "bundleId", id: "com.figma.Desktop" } }]} onPick={() => {}} onClose={() => {}} />,
    );
    const figma = await appButton("Figma");
    expect(figma).toBeDisabled();
    expect(figma).toHaveTextContent("Added");
    expect(await appButton("Slack")).toBeEnabled();
  });

  it("asks for an ID by hand when the apps cannot be listed, and closes", async () => {
    const user = userEvent.setup();
    backend({}, new Error("no apps"));
    const onClose = vi.fn();
    render(<AppPicker platform="linux" title="Pick" onPick={() => {}} onClose={onClose} />);
    expect(await screen.findByText("Nimble couldn't list the apps here. Enter an app ID by hand.")).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Search apps" })).toHaveAttribute("placeholder", "Search apps on this computer");
    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalled();
  });

  it("adds an app entered by hand once it has an ID and a name", async () => {
    const user = userEvent.setup();
    backend({}, []);
    const onPick = vi.fn();
    render(<AppPicker platform="windows" title="Pick" onPick={onPick} onClose={() => {}} />);
    const toggle = screen.getByRole("button", { name: "Enter an app ID by hand" });
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "true");

    await user.click(screen.getByRole("button", { name: "Add app" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Choose an app, or enter its ID.");

    await replaceText(user, screen.getByLabelText("App ID or the path to its .exe"), "C:\\Tools\\tool.exe");
    await user.click(screen.getByRole("button", { name: "Add app" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Give the app a name.");

    await replaceText(user, screen.getByLabelText("Name"), "  Tool  ");
    await user.click(screen.getByRole("button", { name: "Add app" }));
    expect(onPick).toHaveBeenCalledWith("Tool", { kind: "exe", path: "C:\\Tools\\tool.exe" });

    await user.click(toggle);
    expect(screen.queryByLabelText("Name")).not.toBeInTheDocument();
    await screen.findByText("Nimble couldn't list the apps here. Enter an app ID by hand.");
  });
});

describe("AppPicker entry by hand", () => {
  it("adds with Enter and clears its message as you type", async () => {
    const user = userEvent.setup();
    backend({}, []);
    const onPick = vi.fn();
    render(<AppPicker platform="windows" title="Pick" onPick={onPick} onClose={() => {}} />);
    await user.click(screen.getByRole("button", { name: "Enter an app ID by hand" }));
    await user.type(screen.getByLabelText("App ID or the path to its .exe"), "C:\\Tools\\tool.exe{Enter}");
    expect(screen.getByRole("alert")).toHaveTextContent("Give the app a name.");
    await user.type(screen.getByLabelText("Name"), "Tool");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await user.keyboard("{Enter}");
    expect(onPick).toHaveBeenCalledWith("Tool", { kind: "exe", path: "C:\\Tools\\tool.exe" });
  });
});

function Editable({ start, platform = "macos", typeChoice, onChange = () => {} }: {
  start: Target;
  platform?: Platform;
  typeChoice?: boolean;
  onChange?: (target: Target, pickedName?: string) => void;
}) {
  const [target, setTarget] = useState(start);
  return (
    <TargetFields
      target={target}
      platform={platform}
      typeChoice={typeChoice}
      onChange={(next, ...rest) => {
        onChange(next, ...rest);
        setTarget(next);
      }}
    />
  );
}

describe("TargetFields", () => {
  it("switches between target types", async () => {
    const user = userEvent.setup();
    backend();
    const onChange = vi.fn();
    render(<Editable start={{ type: "unavailable" }} onChange={onChange} />);
    const type = screen.getByRole("combobox", { name: "macOS (this computer)" });
    await user.click(type);
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["Not set up", "App", "Folder", "Website", "Command"]);
    await user.click(screen.getByRole("option", { name: "Website" }));
    expect(onChange).toHaveBeenLastCalledWith({ type: "url", url: "" });
    expect(screen.getByText("Enter a full address, such as https://example.com")).toBeInTheDocument();
    await replaceText(user, screen.getByLabelText("Address"), "https://example.com");
    expect(onChange).toHaveBeenLastCalledWith({ type: "url", url: "https://example.com" });
    expect(screen.queryByText("Enter a full address, such as https://example.com")).not.toBeInTheDocument();

    await choose(user, type, "Command");
    expect(screen.getByLabelText("Program")).toBeInTheDocument();
    expect(screen.getByText("Enter a command to run.")).toBeInTheDocument();
  });

  it("opens several websites in the order given", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Editable start={{ type: "url", url: "https://a.example" }} onChange={onChange} />);
    await user.click(screen.getByRole("button", { name: "Add another website" }));
    expect(onChange).toHaveBeenLastCalledWith({ type: "urls", urls: ["https://a.example", ""] });
    expect(screen.getByRole("combobox", { name: "macOS (this computer)" })).toHaveTextContent("Website");
    expect(screen.getByLabelText("Address 2")).toHaveFocus();
    expect(screen.getByText("Enter a full address for every website, such as https://example.com")).toBeInTheDocument();
    await replaceText(user, screen.getByLabelText("Address 2"), "https://b.example");
    expect(screen.getByText("They open one after another, in this order, as tabs in your browser.")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Move address 2 up" }));
    expect(onChange).toHaveBeenLastCalledWith({ type: "urls", urls: ["https://b.example", "https://a.example"] });
    expect(screen.getByRole("button", { name: "Move address 1 up" })).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Move address 1 down" }));
    expect(onChange).toHaveBeenLastCalledWith({ type: "urls", urls: ["https://a.example", "https://b.example"] });

    fireEvent.paste(screen.getByLabelText("Address 2"), { clipboardData: { getData: () => "https://c.example\n\n https://d.example \r\n" } });
    expect(onChange).toHaveBeenLastCalledWith({ type: "urls", urls: ["https://a.example", "https://c.example", "https://d.example"] });
    fireEvent.paste(screen.getByLabelText("Address 1"), { clipboardData: { getData: () => "https://e.example" } });
    expect(onChange).toHaveBeenCalledTimes(5);

    await user.click(screen.getByRole("button", { name: "Remove address 3" }));
    await user.click(screen.getByRole("button", { name: "Remove address 1" }));
    expect(onChange).toHaveBeenLastCalledWith({ type: "url", url: "https://c.example" });
    expect(screen.getByLabelText("Address")).toHaveValue("https://c.example");
    expect(screen.queryByRole("button", { name: /Remove address/ })).not.toBeInTheDocument();
  });

  it("keeps focus with the website addresses after moving or removing one", async () => {
    const user = userEvent.setup();
    render(<Editable start={{ type: "urls", urls: ["https://a.example", "https://b.example", "https://c.example"] }} />);
    await user.click(screen.getByRole("button", { name: "Move address 2 up" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Move address 1 down" })).toHaveFocus());
    await user.click(screen.getByRole("button", { name: "Remove address 3" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Remove address 2" })).toHaveFocus());
    await user.click(screen.getByRole("button", { name: "Remove address 2" }));
    await waitFor(() => expect(screen.getByLabelText("Address")).toHaveFocus());
  });

  it("names this computer on each field when the type is fixed", () => {
    render(<Editable start={{ type: "url", url: "" }} platform="linux" typeChoice={false} />);
    expect(screen.queryByRole("combobox")).not.toBeInTheDocument();
    expect(screen.getByLabelText("Address on Linux (this computer)")).toBeInTheDocument();
  });

  it("edits an app ID and picks from the installed apps on this computer", async () => {
    const user = userEvent.setup();
    backend();
    const onChange = vi.fn();
    render(<Editable start={blankTarget("app", "macos")} onChange={onChange} />);
    expect(screen.queryByLabelText("Identify by")).not.toBeInTheDocument();
    const id = screen.getByLabelText("Bundle ID");
    expect(id).toHaveAttribute("aria-invalid", "true");
    expect(id).toHaveAccessibleDescription(/\S/);
    await replaceText(user, id, "com.apple.Terminal");
    expect(id).not.toHaveAccessibleDescription(/\S/);
    expect(onChange).toHaveBeenLastCalledWith({ type: "app", app: { kind: "bundleId", id: "com.apple.Terminal" } });
    expect(id).toHaveAttribute("aria-invalid", "false");

    await user.click(screen.getByRole("button", { name: "Choose from your apps…" }));
    await user.click(await appButton("Figma"));
    expect(onChange).toHaveBeenLastCalledWith({ type: "app", app: { kind: "bundleId", id: "com.figma.Desktop" } }, "Figma");
    expect(screen.getByLabelText("Bundle ID")).toHaveValue("com.figma.Desktop");
    expect(screen.getByRole("button", { name: "Choose from your apps…" })).toHaveFocus();

    await user.click(screen.getByRole("button", { name: "Choose from your apps…" }));
    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.getByRole("button", { name: "Choose from your apps…" })).toHaveFocus();
  });

  it("chooses how a Windows app is identified, keeping the text", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Editable start={{ type: "app", app: { kind: "aumid", id: "Microsoft.WindowsTerminal" } }} platform="windows" onChange={onChange} />);
    const kind = screen.getByRole("combobox", { name: "Identify by" });
    await choose(user, kind, "Path to the .exe");
    expect(onChange).toHaveBeenLastCalledWith({ type: "app", app: { kind: "exe", path: "Microsoft.WindowsTerminal" } });
    await replaceText(user, screen.getByLabelText("Path to the .exe"), "C:\\wt.exe");
    expect(onChange).toHaveBeenLastCalledWith({ type: "app", app: { kind: "exe", path: "C:\\wt.exe" } });
    await choose(user, kind, "App ID");
    expect(onChange).toHaveBeenLastCalledWith({ type: "app", app: { kind: "aumid", id: "C:\\wt.exe" } });
  });

  it("takes the quotes off paths copied from File Explorer", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    const { unmount } = render(<Editable start={{ type: "app", app: { kind: "exe", path: "" } }} platform="windows" onChange={onChange} />);
    await user.click(screen.getByLabelText("Path to the .exe"));
    await user.paste("\"C:\\My Apps\\run.exe\"");
    expect(onChange).toHaveBeenLastCalledWith({ type: "app", app: { kind: "exe", path: "C:\\My Apps\\run.exe" } });
    expect(screen.getByLabelText("Path to the .exe")).toHaveValue("C:\\My Apps\\run.exe");
    unmount();

    render(<Editable start={{ type: "folder", path: "" }} platform="windows" onChange={onChange} />);
    await user.click(screen.getByRole("textbox", { name: /^Folder/ }));
    await user.paste("\"C:\\My Projects\"");
    expect(onChange).toHaveBeenLastCalledWith({ type: "folder", path: "C:\\My Projects" });
    expect(screen.getByRole("textbox", { name: /^Folder/ })).toHaveValue("C:\\My Projects");
  });

  it("takes the quotes off a folder to run a command in", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(
      <HostContext.Provider value={{ platform: "windows", wayland: false }}>
        <CommandFields command={newShellCommand("npm start")} chooseFolder onChange={onChange} />
      </HostContext.Provider>,
    );
    await user.click(screen.getByRole("textbox", { name: "Run in folder (optional)" }));
    await user.paste("\"C:\\My Projects\"");
    expect(onChange).toHaveBeenLastCalledWith({ ...newShellCommand("npm start"), cwd: "C:\\My Projects" });
  });

  it("describes an empty folder or address field by its problem", () => {
    const { unmount } = render(<Editable start={blankTarget("folder", "macos")} onChange={() => {}} />);
    const folder = screen.getByRole("textbox", { name: /^Folder/ });
    expect(folder).toHaveAttribute("aria-invalid", "true");
    expect(folder).toHaveAccessibleDescription(/\S/);
    unmount();

    render(<Editable start={blankTarget("url", "macos")} onChange={() => {}} />);
    const address = screen.getByRole("textbox", { name: /^Address/ });
    expect(address).toHaveAttribute("aria-invalid", "true");
    expect(address).toHaveAccessibleDescription(/\S/);
  });

  it("chooses a folder with the system picker on this computer", async () => {
    const user = userEvent.setup();
    const calls = backend();
    const onChange = vi.fn();
    render(<Editable start={{ type: "folder", path: "" }} onChange={onChange} />);
    expect(screen.getByText("Choose a folder.")).toBeInTheDocument();
    expect(screen.getByText("It opens in Finder.")).toBeInTheDocument();
    expect(screen.getByLabelText("Folder")).toHaveAttribute("placeholder", "~/Projects");
    await user.click(screen.getByRole("button", { name: "Choose folder…" }));
    await waitFor(() => expect(onChange).toHaveBeenLastCalledWith({ type: "folder", path: "/Users/me/Projects" }));
    expect(requests(calls, "pickFolder")).toEqual([{ kind: "pickFolder" }]);
    await replaceText(user, screen.getByLabelText("Folder"), "/tmp");
    expect(onChange).toHaveBeenLastCalledWith({ type: "folder", path: "/tmp" });
  });

  it("gives a chosen folder to the item as it is by then", async () => {
    const user = userEvent.setup();
    let answer: (path: string) => void = () => {};
    mockCommands({ runtime_request: () => new Promise((resolve) => (answer = resolve)) as never });
    const before = vi.fn();
    const now = vi.fn();
    const fields = (onChange: typeof now) => <TargetFields target={{ type: "folder", path: "" }} platform="macos" onChange={onChange} />;
    const { rerender, unmount } = render(fields(before));
    await user.click(screen.getByRole("button", { name: "Choose folder…" }));
    rerender(fields(now));
    await act(async () => answer("/Users/me/Projects"));
    expect(now).toHaveBeenCalledWith({ type: "folder", path: "/Users/me/Projects" });
    await user.click(screen.getByRole("button", { name: "Choose folder…" }));
    unmount();
    await act(async () => answer("/tmp"));
    expect(now).toHaveBeenCalledTimes(1);
    expect(before).not.toHaveBeenCalled();
  });

  it("keeps the folder when the picker is cancelled or fails", async () => {
    const user = userEvent.setup();
    let fail = false;
    const calls = mockCommands({
      runtime_request: () => {
        if (fail) throw new Error("no picker");
        return null;
      },
    });
    const onChange = vi.fn();
    render(<Editable start={{ type: "folder", path: "" }} platform="windows" onChange={onChange} />);
    expect(screen.getByLabelText("Folder")).toHaveAttribute("placeholder", "C:\\Users\\you\\Projects");
    expect(screen.getByText("It opens in File Explorer.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Choose folder…" }));
    await waitFor(() => expect(calls).toHaveLength(1));
    fail = true;
    await user.click(screen.getByRole("button", { name: "Choose folder…" }));
    await waitFor(() => expect(calls).toHaveLength(2));
    await act(async () => {});
    expect(onChange).not.toHaveBeenCalled();
    expect(await screen.findByRole("alert")).toHaveTextContent("no picker");
    expect(screen.getByRole("textbox", { name: /^Folder/ })).toHaveAccessibleDescription(/no picker/);
  });

  it("says why the folder picker for a command failed", async () => {
    const user = userEvent.setup();
    mockCommands({ runtime_request: () => { throw new Error("no picker"); } });
    render(<><label htmlFor="cwd">Run in folder</label><FolderInput id="cwd" label="the folder to run in" value="" onChange={() => {}} /></>);
    await user.click(screen.getByRole("button", { name: "Choose the folder to run in" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("no picker");
    expect(screen.getByLabelText("Run in folder")).toHaveAccessibleDescription(/no picker/);
  });

  it("edits a command target", async () => {
    const user = userEvent.setup();
    backend();
    const onChange = vi.fn();
    render(<Editable start={{ type: "command", command: newShellCommand("") }} onChange={onChange} />);
    await replaceText(user, screen.getByLabelText("Command"), "npm start");
    expect(onChange).toHaveBeenLastCalledWith({ type: "command", command: newShellCommand("npm start") });
    expect(screen.queryByRole("switch", { name: "Trust this command" })).not.toBeInTheDocument();
  });
});

function EditableCommand({ start, onChange }: { start: CommandSpec; onChange: (command: CommandSpec) => void }) {
  const [command, setCommand] = useState(start);
  return (
    <CommandFields
      command={command}
      onChange={(next) => {
        onChange(next);
        setCommand(next);
      }}
    />
  );
}

describe("text macOS must not correct", () => {
  it.each<[string, Target]>([
    ["Bundle ID on macOS (this computer)", { type: "app", app: { kind: "bundleId", id: "" } }],
    ["Folder on macOS (this computer)", { type: "folder", path: "" }],
    ["Address on macOS (this computer)", { type: "url", url: "" }],
    ["Command", { type: "command", command: newShellCommand("") }],
    ["Run in folder (optional)", { type: "command", command: newShellCommand("") }],
    ["Environment, one NAME=value per line", { type: "command", command: newShellCommand("") }],
    ["Program", { type: "command", command: { ...newShellCommand(""), mode: "argv", program: "", args: [] } as CommandSpec }],
    ["Arguments, one per line", { type: "command", command: { ...newShellCommand(""), mode: "argv", program: "", args: [] } as CommandSpec }],
  ])("turns corrections off for %s", (label, target) => {
    backend();
    render(<TargetFields target={target} platform="macos" typeChoice={false} onChange={() => {}} />);
    expect(screen.getByLabelText(label)).toHaveAttribute("spellcheck", "false");
  });

  it("turns corrections off for a chosen folder and an app ID entered by hand", async () => {
    const user = userEvent.setup();
    backend();
    render(<><label htmlFor="folder">Folder</label><FolderInput id="folder" label="the folder" value="" onChange={() => {}} />
      <AppPicker platform="macos" title="Choose an app" onPick={() => {}} onClose={() => {}} /></>);
    await user.click(screen.getByRole("button", { name: "Enter an app ID by hand" }));
    expect(screen.getByLabelText("Folder")).toHaveAttribute("spellcheck", "false");
    expect(screen.getByLabelText(/bundle ID/i)).toHaveAttribute("spellcheck", "false");
  });
});

describe("CommandFields", () => {
  it("edits a shell script, its folder and the advanced limits", async () => {
    const user = userEvent.setup();
    backend();
    const onChange = vi.fn();
    render(<EditableCommand start={{ ...newShellCommand("echo hi"), env: [{ name: "A", value: "1" }] }} onChange={onChange} />);
    expect(screen.getByLabelText("Command")).toHaveValue("echo hi");
    expect(screen.queryByText("This command runs a program with its arguments, without a shell.")).not.toBeInTheDocument();

    await replaceText(user, screen.getByLabelText("Run in folder (optional)"), "~/app");
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ cwd: "~/app" }));
    await replaceText(user, screen.getByLabelText("Run in folder (optional)"), "");
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ cwd: null }));

    expect(screen.getByText("Advanced")).toBeInTheDocument();
    const timeout = screen.getByLabelText("Stop it after (seconds)");
    expect(timeout).toHaveValue(60);
    await replaceText(user, timeout, "90");
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ timeoutMs: 90000 }));
    await replaceText(user, timeout, "0");
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ timeoutMs: 1000 }));

    const output = screen.getByLabelText("Output kept (KB)");
    expect(output).toHaveValue(64);
    await replaceText(user, output, "128");
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ maxOutputBytes: 131072 }));
    await replaceText(user, output, "-5");
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ maxOutputBytes: 0 }));

    const env = screen.getByLabelText("Environment, one NAME=value per line");
    expect(env).toHaveValue("A=1");
    await replaceText(user, env, "A=1\n\nTOKEN=a=b\nFLAG");
    expect(onChange).toHaveBeenLastCalledWith(
      expect.objectContaining({ env: [{ name: "A", value: "1" }, { name: "TOKEN", value: "a=b" }, { name: "FLAG", value: "" }] }),
    );
  });

  it("shows the saved environment again when an edit is discarded", async () => {
    const user = userEvent.setup();
    backend();
    const saved = { ...newShellCommand("echo hi"), env: [{ name: "A", value: "1" }] };
    const { rerender } = render(<CommandFields command={saved} onChange={vi.fn()} />);
    const env = screen.getByLabelText("Environment, one NAME=value per line");
    const edited = { ...saved, env: [{ name: "B", value: "2" }] };
    await replaceText(user, env, "B=2");
    rerender(<CommandFields command={edited} onChange={vi.fn()} />);
    expect(env).toHaveValue("B=2");
    rerender(<CommandFields command={saved} onChange={vi.fn()} />);
    expect(env).toHaveValue("A=1");
  });

  it("lets a limit be cleared and typed again without jumping back", async () => {
    const user = userEvent.setup();
    backend();
    const onChange = vi.fn();
    render(<EditableCommand start={newShellCommand("echo hi")} onChange={onChange} />);
    const timeout = screen.getByLabelText("Stop it after (seconds)");
    await user.clear(timeout);
    expect(timeout).toHaveValue(null);
    await user.type(timeout, "30");
    expect(timeout).toHaveValue(30);
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ timeoutMs: 30000 }));
    await user.clear(timeout);
    await user.tab();
    expect(timeout).toHaveValue(30);

    const output = screen.getByLabelText("Output kept (KB)");
    await user.clear(output);
    await user.type(output, "8");
    expect(output).toHaveValue(8);
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ maxOutputBytes: 8192 }));
  });

  it("edits a program and its arguments", async () => {
    const user = userEvent.setup();
    backend();
    const onChange = vi.fn();
    const start: CommandSpec = { mode: "argv", program: "git", args: ["status"], cwd: null, env: [], timeoutMs: 60000, maxOutputBytes: 65536 };
    render(<EditableCommand start={start} onChange={onChange} />);
    expect(screen.getByText("This command runs a program with its arguments, without a shell.")).toBeInTheDocument();
    await replaceText(user, screen.getByLabelText("Program"), "npm");
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ program: "npm" }));
    const args = screen.getByLabelText("Arguments, one per line");
    expect(args).toHaveValue("status");
    await replaceText(user, args, "run\ndev");
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ args: ["run", "dev"] }));
    await replaceText(user, args, "");
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ args: [] }));
  });

  it("leaves out new lines after the last argument but keeps an empty one between others", async () => {
    const user = userEvent.setup();
    backend();
    const onChange = vi.fn();
    render(<EditableCommand start={{ ...newShellCommand(""), mode: "argv", program: "git", args: [] } as CommandSpec} onChange={onChange} />);
    const args = screen.getByLabelText("Arguments, one per line");
    await user.type(args, "commit{Enter}{Enter}");
    expect(args).toHaveValue("commit\n\n");
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ args: ["commit"] }));
    await user.type(args, "-m{Enter}");
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ args: ["commit", "", "-m"] }));
  });

  it("shows limits under a whole second or KB as they are", async () => {
    const user = userEvent.setup();
    backend();
    const onChange = vi.fn();
    render(<EditableCommand start={{ ...newShellCommand("echo hi"), timeoutMs: 400, maxOutputBytes: 512 }} onChange={onChange} />);
    const timeout = screen.getByLabelText<HTMLInputElement>("Stop it after (seconds)");
    const output = screen.getByLabelText<HTMLInputElement>("Output kept (KB)");
    expect(timeout).toHaveValue(0.4);
    expect(timeout).toBeValid();
    expect(output).toHaveValue(0.5);
    expect(output).toBeValid();
    await replaceText(user, timeout, "1.4");
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ timeoutMs: 1400 }));
    await replaceText(user, output, "0.25");
    expect(onChange).toHaveBeenLastCalledWith(expect.objectContaining({ maxOutputBytes: 256 }));
  });
});
