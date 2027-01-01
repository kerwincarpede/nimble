import type { ReactNode } from "react";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { replaceText } from "../test/replaceText";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { HostContext } from "../app/platform";
import type { Action, Platform } from "../runtime/types";
import { mockCommands } from "../test/mockCommands";
import { AddMenu, Adder } from "./AddItem";
import { forgetInstalledApps } from "./apps";

const SLACK = { kind: "bundleId", id: "com.tinyspeck.slackmacgap" } as const;

function host(platform: Platform) {
  return ({ children }: { children: ReactNode }) => (
    <HostContext.Provider value={{ platform, wayland: false }}>{children}</HostContext.Provider>
  );
}

function backend(picked: () => string | null = () => "/Users/me/Code/nimble") {
  return mockCommands({
    workspace_request: () => [{ name: "Slack", app: SLACK }, { name: "Figma", app: { kind: "bundleId", id: "com.figma.Desktop" } }],
    runtime_request: ({ request }) => {
      if (request.kind === "pickFolder") return picked();
      throw new Error(`Unexpected ${request.kind}`);
    },
  });
}

beforeEach(() => {
  forgetInstalledApps();
  vi.spyOn(crypto, "randomUUID").mockReturnValue("1-2-3-4-5");
});

describe("AddMenu", () => {
  it("opens the four kinds and reports the one chosen", async () => {
    const user = userEvent.setup();
    const onChoose = vi.fn();
    render(<AddMenu onChoose={onChoose} />);
    const button = screen.getByRole("button", { name: "Add" });
    expect(button).toHaveAttribute("aria-expanded", "false");
    await user.click(button);
    expect(button).toHaveAttribute("aria-expanded", "true");
    const items = within(screen.getByRole("menu")).getAllByRole("menuitem");
    expect(items.map((item) => item.textContent)).toEqual([
      "An appOpens it, then puts its window in place.",
      "A folderOpens it in Finder or the app you choose for folders.",
      "A websiteOpens an address in your browser, or the app that owns it.",
      "A commandRuns it with sh.",
    ]);
    await user.click(screen.getByRole("menuitem", { name: /website/ }));
    expect(onChoose).toHaveBeenCalledWith("url");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });

  it("names this platform's file manager and takes a label", async () => {
    const user = userEvent.setup();
    render(<AddMenu onChoose={() => {}} label="Add item" />, { wrapper: host("linux") });
    await user.click(screen.getByRole("button", { name: "Add item" }));
    expect(screen.getByRole("menuitem", { name: /A folder/ })).toHaveTextContent("Opens it in Files");
  });

  it("names the shell Windows runs a command with", async () => {
    const user = userEvent.setup();
    render(<AddMenu onChoose={() => {}} />, { wrapper: host("windows") });
    await user.click(screen.getByRole("button", { name: "Add" }));
    expect(screen.getByRole("menuitem", { name: /A command/ })).toHaveTextContent("Runs it with Command Prompt.");
  });

  it("closes with Escape, a click outside or a second click", async () => {
    const user = userEvent.setup();
    render(
      <>
        <AddMenu onChoose={() => {}} />
        <p>Outside</p>
      </>,
    );
    const button = screen.getByRole("button", { name: "Add" });

    await user.click(button);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    await user.keyboard("{Escape}");

    await user.click(button);
    fireEvent.mouseDown(screen.getByRole("menuitem", { name: /An app/ }));
    expect(screen.getByRole("menu")).toBeInTheDocument();
    await user.click(screen.getByText("Outside"));
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();

    await user.click(button);
    await user.click(button);
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });
});

describe("AddMenu keyboard", () => {
  it("moves focus into the menu and through its items with the arrow keys", async () => {
    const user = userEvent.setup();
    const onChoose = vi.fn();
    render(<AddMenu onChoose={onChoose} />);
    const button = screen.getByRole("button", { name: "Add" });
    button.focus();
    await user.keyboard("{Enter}");
    expect(screen.getByRole("menuitem", { name: /An app/ })).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("menuitem", { name: /A folder/ })).toHaveFocus();
    await user.keyboard("{ArrowUp}{ArrowUp}");
    expect(screen.getByRole("menuitem", { name: /A command/ })).toHaveFocus();
    await user.keyboard("{Home}");
    expect(screen.getByRole("menuitem", { name: /An app/ })).toHaveFocus();
    await user.keyboard("{End}{Enter}");
    expect(onChoose).toHaveBeenCalledWith("command");
    expect(button).toHaveFocus();
  });

  it("closes when Tab leaves it", async () => {
    const user = userEvent.setup();
    render(<><AddMenu onChoose={() => {}} /><button type="button">After</button></>);
    await user.click(screen.getByRole("button", { name: "Add" }));
    await user.tab();
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });
});

describe("Adder", () => {
  it("adds a picked app for this platform only", async () => {
    const user = userEvent.setup();
    backend();
    const onAdd = vi.fn();
    render(<Adder kind="app" taken={[{ app: SLACK }]} onAdd={onAdd} onClose={() => {}} />);
    const list = screen.getByRole("listbox", { name: "Installed apps" });
    expect(await within(list).findByRole("option", { name: /Slack/ })).toBeDisabled();
    await user.click(within(list).getByRole("option", { name: /Figma/ }));
    expect(onAdd).toHaveBeenCalledWith({
      id: "1-2-3-4-5",
      label: "Figma",
      targets: { macos: { type: "app", app: { kind: "bundleId", id: "com.figma.Desktop" } }, windows: { type: "unavailable" }, linux: { type: "unavailable" } },
    });
  });

  it("adds each app that shares a program with its own arguments", async () => {
    const user = userEvent.setup();
    const app = { kind: "exe", path: "C:\\Chrome\\chrome_proxy.exe" } as const;
    const [mail, maps, notes] = ["mail", "maps", "notes"].map((id) => ({ name: id, app, args: [`--app-id=${id}`] }));
    mockCommands({ workspace_request: () => [mail, maps, notes] });
    const onAddMany = vi.fn<(actions: Action[]) => void>();
    render(<Adder kind="app" taken={[{ app, args: mail.args }]} onAdd={() => {}} onAddMany={onAddMany} onClose={() => {}} />, { wrapper: host("windows") });
    const option = (name: RegExp) => within(screen.getByRole("listbox", { name: "Installed apps" })).findByRole("option", { name });
    expect(await option(/mail/)).toBeDisabled();
    await user.click(await option(/maps/));
    await user.click(await option(/notes/));
    expect(within(screen.getByRole("list", { name: "Selected apps" })).getAllByRole("button")).toHaveLength(2);
    await user.click(screen.getByRole("button", { name: "Add 2 apps" }));
    expect(onAddMany.mock.calls[0][0].map(({ label, targets }) => [label, targets.windows])).toEqual([
      ["maps", { type: "app", app, args: maps.args }],
      ["notes", { type: "app", app, args: notes.args }],
    ]);
  });

  it("adds a chosen folder named after its last part", async () => {
    const user = userEvent.setup();
    const calls = backend();
    const onAdd = vi.fn();
    render(<Adder kind="folder" taken={[]} onAdd={onAdd} onClose={() => {}} />);
    expect(screen.getByText("Add a folder")).toBeInTheDocument();
    expect(screen.getByText("It opens in Finder.")).toBeInTheDocument();
    expect(screen.getByLabelText("Folder")).toHaveAttribute("placeholder", "~/Projects");

    await user.click(screen.getByRole("button", { name: "Add folder" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Choose a folder.");

    await user.click(screen.getByRole("button", { name: "Choose folder…" }));
    await waitFor(() => expect(screen.getByLabelText("Folder")).toHaveValue("/Users/me/Code/nimble"));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(calls.map((call) => call.payload)).toContainEqual({ request: { kind: "pickFolder" } });

    await user.click(screen.getByRole("button", { name: "Add folder" }));
    expect(onAdd).toHaveBeenLastCalledWith(
      expect.objectContaining({ label: "nimble", targets: expect.objectContaining({ macos: { type: "folder", path: "/Users/me/Code/nimble" } }) }),
    );

    await replaceText(user, screen.getByLabelText("Name"), " Nimble source ");
    await user.click(screen.getByRole("button", { name: "Add folder" }));
    expect(onAdd).toHaveBeenLastCalledWith(expect.objectContaining({ label: "Nimble source" }));
  });

  it("names a Windows folder from its path, or the path itself for a root", async () => {
    const user = userEvent.setup();
    const onAdd = vi.fn();
    render(<Adder kind="folder" taken={[]} onAdd={onAdd} onClose={() => {}} />, { wrapper: host("windows") });
    expect(screen.getByText("It opens in File Explorer.")).toBeInTheDocument();
    const folder = screen.getByLabelText("Folder");
    expect(folder).toHaveAttribute("placeholder", "C:\\Users\\you\\Projects");
    await replaceText(user, folder, "C:\\Users\\me\\Projects\\");
    await user.click(screen.getByRole("button", { name: "Add folder" }));
    expect(onAdd).toHaveBeenLastCalledWith(expect.objectContaining({ label: "Projects", targets: expect.objectContaining({ windows: { type: "folder", path: "C:\\Users\\me\\Projects\\" } }) }));
    await replaceText(user, folder, "\"C:\\Users\\me\\My Code\"");
    expect(folder).toHaveValue("C:\\Users\\me\\My Code");
    await replaceText(user, folder, "/");
    await user.click(screen.getByRole("button", { name: "Add folder" }));
    expect(onAdd).toHaveBeenLastCalledWith(expect.objectContaining({ label: "/" }));
  });

  it("keeps the folder when the picker is cancelled, and shows a picker failure", async () => {
    const user = userEvent.setup();
    let answer: () => string | null = () => null;
    const calls = backend(() => answer());
    render(<Adder kind="folder" taken={[]} onAdd={() => {}} onClose={() => {}} />);
    await user.click(screen.getByRole("button", { name: "Choose folder…" }));
    await waitFor(() => expect(calls).toHaveLength(1));
    await act(async () => {});
    expect(screen.getByLabelText("Folder")).toHaveValue("");
    answer = () => {
      throw new Error("No picker here");
    };
    await user.click(screen.getByRole("button", { name: "Choose folder…" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No picker here");
  });

  it("checks a website address and names it after its host", async () => {
    const user = userEvent.setup();
    const onAdd = vi.fn();
    const onClose = vi.fn();
    render(<Adder kind="url" taken={[]} onAdd={onAdd} onClose={onClose} />);
    expect(screen.getByText("Add a website")).toBeInTheDocument();
    const address = screen.getByLabelText("Address");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Add website" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Enter a full address, such as https://example.com");
    expect(onAdd).not.toHaveBeenCalled();

    await replaceText(user, address, "linear.app");
    expect(address).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByRole("alert")).toHaveTextContent("Enter a full address, such as https://example.com");

    await replaceText(user, address, " https://linear.app/acme ");
    expect(address).toHaveAttribute("aria-invalid", "false");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Add website" }));
    expect(onAdd).toHaveBeenLastCalledWith(
      expect.objectContaining({ label: "linear.app", targets: expect.objectContaining({ macos: { type: "url", url: "https://linear.app/acme" } }) }),
    );

    await replaceText(user, screen.getByLabelText("Name"), "Linear");
    await user.click(screen.getByRole("button", { name: "Add website" }));
    expect(onAdd).toHaveBeenLastCalledWith(expect.objectContaining({ label: "Linear" }));

    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalled();
  });

  it("names a link without a host after the address itself", async () => {
    const user = userEvent.setup();
    const onAdd = vi.fn();
    render(<Adder kind="url" taken={[]} onAdd={onAdd} onClose={() => {}} />);
    await replaceText(user, screen.getByLabelText("Address"), "mailto:me@example.com");
    await user.click(screen.getByRole("button", { name: "Add website" }));
    expect(onAdd).toHaveBeenLastCalledWith(expect.objectContaining({ label: "mailto:me@example.com" }));
  });

  it("keeps the address as the name when it cannot be parsed", async () => {
    const user = userEvent.setup();
    const onAdd = vi.fn();
    const parse = vi.spyOn(globalThis, "URL").mockImplementation(() => {
      throw new TypeError("Invalid URL");
    });
    render(<Adder kind="url" taken={[]} onAdd={onAdd} onClose={() => {}} />);
    await replaceText(user, screen.getByLabelText("Address"), "raycast://extensions/x");
    await user.click(screen.getByRole("button", { name: "Add website" }));
    parse.mockRestore();
    expect(onAdd).toHaveBeenLastCalledWith(expect.objectContaining({ label: "raycast://extensions/x" }));
  });

  it("adds a folder or a website when Enter is pressed in a field", async () => {
    const user = userEvent.setup();
    const onAdd = vi.fn();
    const { unmount } = render(<Adder kind="folder" taken={[]} onAdd={onAdd} onClose={() => {}} />);
    await user.type(screen.getByLabelText("Folder"), "~/Code/nimble{Enter}");
    expect(onAdd).toHaveBeenLastCalledWith(expect.objectContaining({ label: "nimble" }));
    unmount();

    render(<Adder kind="url" taken={[]} onAdd={onAdd} onClose={() => {}} />);
    await user.type(screen.getByLabelText("Address"), "https://linear.app{Enter}");
    expect(onAdd).toHaveBeenLastCalledWith(expect.objectContaining({ label: "linear.app" }));
  });

  it("adds a command when Enter is pressed in its Name field", async () => {
    const user = userEvent.setup();
    const onAdd = vi.fn<(action: Action) => void>();
    render(<Adder kind="command" taken={[]} onAdd={onAdd} onClose={() => {}} />, { wrapper: host("linux") });
    await replaceText(user, screen.getByLabelText("Command"), "npm start");
    await user.type(screen.getByLabelText("Name"), "Start{Enter}");
    expect(onAdd).toHaveBeenLastCalledWith(expect.objectContaining({ label: "Start" }));
  });

  it("ties each add problem to the field it is about", async () => {
    const user = userEvent.setup();
    const { unmount } = render(<Adder kind="folder" taken={[]} onAdd={() => {}} onClose={() => {}} />);
    await user.click(screen.getByRole("button", { name: "Add folder" }));
    expect(screen.getByLabelText("Folder")).toHaveAccessibleDescription("Choose a folder.");
    expect(screen.getByLabelText("Folder")).toHaveAttribute("aria-invalid", "true");
    unmount();

    const second = render(<Adder kind="url" taken={[]} onAdd={() => {}} onClose={() => {}} />);
    await user.type(screen.getByLabelText("Address"), "nope");
    expect(screen.getByLabelText("Address")).toHaveAccessibleDescription(screen.getByRole("alert").textContent ?? "");
    second.unmount();

    render(<Adder kind="command" taken={[]} onAdd={() => {}} onClose={() => {}} />, { wrapper: host("linux") });
    await user.click(screen.getByRole("button", { name: "Add command" }));
    expect(screen.getByLabelText("Command")).toHaveAccessibleDescription("Enter a command to run.");
    expect(screen.getByLabelText("Command")).toHaveAttribute("aria-invalid", "true");
  });

  it("starts each add form in the form, like the website and command forms", () => {
    render(<Adder kind="folder" taken={[]} onAdd={() => {}} onClose={() => {}} />);
    expect(screen.getByRole("button", { name: "Choose folder…" })).toHaveFocus();
  });

  it("clears the missing folder message once a folder is typed", async () => {
    const user = userEvent.setup();
    render(<Adder kind="folder" taken={[]} onAdd={() => {}} onClose={() => {}} />);
    await user.click(screen.getByRole("button", { name: "Add folder" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Choose a folder.");
    await user.type(screen.getByLabelText("Folder"), "~/Code");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it.each([["command", "Command"], ["command", "Run in folder (optional)"], ["folder", "Folder"], ["url", "Address"]] as const)("keeps macOS from correcting the %s form's %s", (kind, label) => {
    backend();
    render(<Adder kind={kind} taken={[]} onAdd={() => {}} onClose={() => {}} />, { wrapper: host("macos") });
    expect(screen.getByLabelText(label)).toHaveAttribute("spellcheck", "false");
  });

  it("adds a shell command named after its first line", async () => {
    const user = userEvent.setup();
    backend();
    const onAdd = vi.fn<(action: Action) => void>();
    render(<Adder kind="command" taken={[]} onAdd={onAdd} onClose={() => {}} />, { wrapper: host("linux") });
    expect(screen.getByText("Add a command")).toBeInTheDocument();
    expect(screen.queryByRole("switch", { name: "Trust this command" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Add command" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Enter a command to run.");

    await replaceText(user, screen.getByLabelText("Run in folder (optional)"), "~/app");
    await replaceText(user, screen.getByLabelText("Command"), "docker compose up --build --remove-orphans now\nnpm start");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Add command" }));
    const added = onAdd.mock.lastCall?.[0];
    expect(added?.label).toBe("docker compose up --build --remove-orpha");
    expect(added?.targets.linux).toEqual({
      type: "command",
      command: expect.objectContaining({ mode: "shell", script: "docker compose up --build --remove-orphans now\nnpm start", cwd: "~/app" }),
    });

    await replaceText(user, screen.getByLabelText("Run in folder (optional)"), "");
    await replaceText(user, screen.getByLabelText("Name"), "Start services");
    await user.click(screen.getByRole("button", { name: "Add command" }));
    expect(onAdd.mock.lastCall?.[0]).toEqual(expect.objectContaining({ label: "Start services", targets: expect.objectContaining({ linux: expect.objectContaining({ command: expect.objectContaining({ cwd: null }) }) }) }));
    await act(async () => {});
  });
});
