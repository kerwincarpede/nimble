import { emit } from "@tauri-apps/api/event";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent, { type UserEvent } from "@testing-library/user-event";
import { leaveClickedButtonsUnfocused } from "../test/webkitFocus";
import { replaceText } from "../test/replaceText";
import { afterEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { rememberCharacters } from "../app/keys";
import { OpenSettingsContext } from "../app/openSettings";
import { HostContext, type Host } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import { unavailableTargets, type Permissions, type Target } from "../runtime/types";
import { choose } from "../test/choose";
import { setLocale } from "../test/locale";
import { mockCommands, type CommandHandlers } from "../test/mockCommands";
import { NO_LAYOUT } from "../live-workspaces/keyStyles";
import { forgetInstalledApps } from "../workspace/apps";
import type { Profile } from "../workspace/api";
import { resetSettings } from "../runtime/settingStore";
import { CAPS_LOCK_EVENT } from "./api";
import { ItemSettings, LeaderSettings } from "./Inspector";
import type { Leader, LeaderStatus, MenuItem } from "./types";
import { physicalMenuKey } from "./workspaceLayerModel";

const main: Leader = {
  id: "main",
  name: "Main",
  trigger: { key: "MetaRight", mode: "tap", holdMs: 300 },
  helpMode: "delayed",
  helpDelayMs: 2000,
  items: [],
};
const code: Leader = { ...main, id: "code", name: "Code", trigger: { key: "Control+Alt+KeyK", mode: "shortcut", holdMs: 300 } };

const status: LeaderStatus = {
  defaultTrigger: { key: "MetaRight", mode: "tap", holdMs: 300 },
  error: null,
  suggestions: [],
  nativeInput: true,
  portal: { state: "notUsed" },
};

const allowed: Permissions = { accessibility: "allowed", inputMonitoring: "allowed" };

function backend(handlers: CommandHandlers = {}, permissions: Permissions = allowed) {
  return mockCommands({
    runtime_request: ({ request }) => {
      if (request.kind === "permissions") return permissions;
      throw new Error(`Unexpected ${request.kind}`);
    },
    leader_request: () => null,
    ...handlers,
  });
}

const german: CommandHandlers = {
  runtime_request: ({ request }) => {
    if (request.kind === "keyLayout") return { ...NO_LAYOUT, recorded: { KeyY: "KeyZ", KeyZ: "KeyY", Comma: "Comma", Semicolon: null } };
    throw new Error(`Unexpected ${request.kind}`);
  },
};

type LeaderProps = Parameters<typeof LeaderSettings>[0];

function showLeader(props: Partial<LeaderProps> = {}, host: Host = { platform: "macos", wayland: false }) {
  const onChange = vi.fn();
  const onRemove = vi.fn();
  const openSettings = vi.fn();
  const view = render(
    <HostContext.Provider value={host}>
      <OpenSettingsContext.Provider value={openSettings}>
        <ToastProvider>
          <LeaderSettings leader={main} leaders={[main, code]} status={status} saved onChange={onChange} onRemove={onRemove} {...props} />
        </ToastProvider>
      </OpenSettingsContext.Provider>
    </HostContext.Provider>,
  );
  return { onChange, onRemove, openSettings, ...view };
}

const bigKey = () => screen.getByRole("button", { name: /leader key:|^Listening/ });

async function listen(user: UserEvent) {
  await user.click(bigKey());
  return screen.findByRole("button", { name: "Listening. Press the key you want. Esc to stop." });
}

describe("LeaderSettings", () => {
  afterEach(() => vi.useRealTimers());

  it("renames the leader and asks for a name when it is empty", async () => {
    const user = userEvent.setup();
    backend();
    const { onChange, rerender } = showLeader();
    const name = screen.getByLabelText("Leader name");
    expect(name).toHaveValue("Main");
    await replaceText(user, name, "Apps");
    expect(onChange).toHaveBeenCalledWith({ ...main, name: "Apps" });
    rerender(
      <HostContext.Provider value={{ platform: "macos", wayland: false }}>
        <LeaderSettings leader={{ ...main, name: " " }} leaders={[main, code]} status={status} saved onChange={onChange} onRemove={() => {}} />
      </HostContext.Provider>,
    );
    expect(screen.getByText("Name this leader.")).toBeInTheDocument();
    expect(screen.getByLabelText("Leader name")).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByLabelText("Leader name")).toHaveAccessibleDescription("Name this leader.");
  });

  it("edits and clears the optional description", async () => {
    const user = userEvent.setup();
    backend();
    const { onChange, rerender } = showLeader();
    const description = screen.getByLabelText("Description");
    expect(description).toHaveValue("");
    await replaceText(user, description, "Daily apps and links");
    expect(onChange).toHaveBeenLastCalledWith({ ...main, description: "Daily apps and links" });
    rerender(
      <HostContext.Provider value={{ platform: "macos", wayland: false }}>
        <LeaderSettings leader={{ ...main, description: "Daily apps and links" }} leaders={[main, code]} status={status} saved onChange={onChange} onRemove={() => {}} />
      </HostContext.Provider>,
    );
    await replaceText(user, screen.getByLabelText("Description"), "");
    expect(onChange).toHaveBeenLastCalledWith(main);
  });

  it("records a tapped key, then stops listening", async () => {
    const user = userEvent.setup();
    const calls = backend();
    const { onChange } = showLeader();
    expect(screen.getByText("Tap Right ⌘ anywhere to open this menu.")).toBeInTheDocument();
    const key = await listen(user);
    expect(calls).toContainEqual({ cmd: "leader_request", payload: { request: { kind: "recordTrigger", enabled: true } } });
    expect(screen.getByText("Press the key you want. Esc to stop.")).toBeInTheDocument();
    expect(key).toHaveTextContent("…");
    fireEvent.keyDown(key, { code: "F12", key: "F12", repeat: true });
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.keyDown(key, { code: "F12", key: "F12" });
    expect(onChange).toHaveBeenCalledWith({ ...main, trigger: { ...main.trigger, key: "F12" } });
    await waitFor(() => expect(calls).toContainEqual({ cmd: "leader_request", payload: { request: { kind: "recordTrigger", enabled: false } } }));
    expect(screen.getByRole("button", { name: /Main leader key: Tap Right ⌘/ })).toBeInTheDocument();
  });

  it("takes a fresh press on Linux that WebKit marks as a repeat", async () => {
    const user = userEvent.setup();
    backend(german);
    const { onChange } = showLeader({ leader: code }, { platform: "linux", wayland: false });
    fireEvent.keyDown(await listen(user), { code: "KeyK", key: "k", ctrlKey: true, altKey: true, repeat: true });
    expect(onChange).toHaveBeenCalledWith({ ...code, trigger: { ...code.trigger, key: "Control+Alt+KeyK" } });
  });

  it("records the letter a German keyboard types on Windows", async () => {
    const user = userEvent.setup();
    backend();
    const { onChange } = showLeader({ leader: code }, { platform: "windows", wayland: false });
    fireEvent.keyDown(await listen(user), { code: "KeyY", key: "z", keyCode: 90, ctrlKey: true, altKey: true });
    expect(onChange).toHaveBeenCalledWith({ ...code, trigger: { ...code.trigger, key: "Control+Alt+KeyZ" } });
  });

  it("records the letter a German keyboard types on Linux", async () => {
    const user = userEvent.setup();
    backend(german);
    const { onChange } = showLeader({ leader: code }, { platform: "linux", wayland: false });
    fireEvent.keyDown(await listen(user), { code: "KeyY", key: "z", keyCode: 90, ctrlKey: true, altKey: true });
    expect(onChange).toHaveBeenCalledWith({ ...code, trigger: { ...code.trigger, key: "Control+Alt+KeyZ" } });
  });

  it("says when a Linux keyboard's key can't be used in a shortcut, and keeps listening", async () => {
    const user = userEvent.setup();
    backend(german);
    const { onChange } = showLeader({ leader: code }, { platform: "linux", wayland: false });
    const key = await listen(user);
    fireEvent.keyDown(key, { code: "Semicolon", key: "ö", ctrlKey: true, altKey: true });
    expect(screen.getByRole("alert")).toHaveTextContent("Nimble can't use the ö key in a shortcut. Press another key.");
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.keyDown(key, { code: "Comma", key: ",", ctrlKey: true, altKey: true });
    expect(onChange).toHaveBeenCalledWith({ ...code, trigger: { ...code.trigger, key: "Control+Alt+Comma" } });
  });

  it("says a UK keyboard's backtick can't be a shortcut on Windows", async () => {
    const user = userEvent.setup();
    backend();
    const { onChange } = showLeader({ leader: code }, { platform: "windows", wayland: false });
    fireEvent.keyDown(await listen(user), { code: "Backquote", key: "`", keyCode: 223, ctrlKey: true, altKey: true });
    expect(onChange).not.toHaveBeenCalled();
    expect(screen.getByText("Nimble can't use the ` key in a shortcut. Press another key.")).toBeInTheDocument();
  });

  it("stops listening on Esc and on blur", async () => {
    const user = userEvent.setup();
    backend();
    const { onChange } = showLeader();
    fireEvent.keyDown(bigKey(), { code: "KeyA", key: "a" });
    expect(onChange).not.toHaveBeenCalled();

    fireEvent.keyDown(await listen(user), { code: "Escape", key: "Escape" });
    expect(bigKey()).toHaveAccessibleName(/Main leader key/);

    await listen(user);
    await user.click(screen.getByRole("textbox", { name: "Leader name" }));
    expect(bigKey()).toHaveAccessibleName(/Main leader key/);

    expect(onChange).not.toHaveBeenCalled();
  });

  it("stops listening after fifteen seconds", async () => {
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    vi.useFakeTimers({ shouldAdvanceTime: true });
    backend();
    showLeader();
    await listen(user);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(15_000);
    });
    expect(bigKey()).toHaveAccessibleName(/Main leader key/);
  });

  it("explains keys Tap and Hold cannot use", async () => {
    const user = userEvent.setup();
    backend();
    const { onChange } = showLeader({ status: { ...status, defaultTrigger: null } });
    const key = await listen(user);
    fireEvent.keyDown(key, { code: "KeyA", key: "a", ctrlKey: true });
    expect(screen.getByRole("alert")).toHaveTextContent("Tap and Hold use one key on its own. Choose Shortcut for a combination.");
    fireEvent.keyDown(key, { code: "KeyA", key: "a" });
    expect(screen.getByRole("alert")).toHaveTextContent("Use Tab, Space, F1 to F19, Right ⌘, Right ⌥ or Right ⌃.");
    fireEvent.keyDown(key, { code: "F24", key: "F24" });
    expect(screen.getByRole("alert")).toHaveTextContent("F24 cannot be captured for Tap or Hold");
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.keyDown(key, { code: "MetaRight", key: "Meta", metaKey: true });
    expect(onChange).toHaveBeenCalledWith(main);
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("records a shortcut with its modifiers on Linux", async () => {
    const user = userEvent.setup();
    backend();
    const { onChange } = showLeader({ leader: code }, { platform: "linux", wayland: false });
    expect(screen.getByText("Press Ctrl+Alt+K anywhere to open this menu.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Change shortcut" })).toBeInTheDocument();
    const key = await listen(user);
    fireEvent.keyDown(key, { code: "ShiftLeft", key: "Shift", shiftKey: true });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    fireEvent.keyDown(key, { code: "Unidentified", key: "Unidentified" });
    expect(screen.getByRole("alert")).toHaveTextContent("Press the main key of the shortcut while holding any modifiers.");
    fireEvent.keyDown(key, { code: "Space", key: " ", ctrlKey: true, altKey: true });
    expect(onChange).toHaveBeenCalledWith({ ...code, trigger: { ...code.trigger, key: "Control+Alt+Space" } });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("names the Linux keys Tap and Hold can use", async () => {
    const user = userEvent.setup();
    backend();
    showLeader({ leader: { ...main, trigger: { key: "", mode: "hold", holdMs: 300 } } }, { platform: "linux", wayland: false });
    expect(screen.getByText("No key yet. Click the key to record one.")).toBeInTheDocument();
    expect(bigKey()).toHaveTextContent("—");
    await user.click(screen.getByRole("button", { name: "Change key" }));
    const key = await screen.findByRole("button", { name: /^Listening/ });
    fireEvent.keyDown(key, { code: "KeyQ", key: "q" });
    expect(screen.getByRole("alert")).toHaveTextContent("Use Tab, Space, F1 to F24, Right Super, Right Alt, Right Ctrl, Menu, Insert, Pause or Scroll Lock.");
  });

  it("shows why recording could not start", async () => {
    const user = userEvent.setup();
    backend({
      leader_request: ({ request }) => {
        if (request.kind === "recordTrigger") throw new Error("The keyboard is busy");
        return null;
      },
    });
    showLeader();
    await user.click(bigKey());
    expect(await screen.findByRole("alert")).toHaveTextContent("The keyboard is busy");
    expect(bigKey()).toHaveAccessibleName(/Main leader key/);
  });

  it("calls Hold on a right modifier Tap or hold, since a quick tap opens it too", () => {
    backend();
    const { onChange, rerender } = showLeader();
    const held: Leader = { ...main, trigger: { ...main.trigger, mode: "hold" } };
    rerender(
      <HostContext.Provider value={{ platform: "macos", wayland: false }}>
        <LeaderSettings leader={held} leaders={[held, code]} status={status} saved onChange={onChange} onRemove={() => {}} />
      </HostContext.Provider>,
    );
    expect(screen.getByRole("radio", { name: "Tap or hold" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText("Tap or hold Right ⌘ anywhere to open this menu.")).toBeInTheDocument();
    expect(screen.getByText(/Tap the key, or hold it, to open the menu/)).toBeInTheDocument();
    expect(screen.getByLabelText("Hold for")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Main leader key: Tap or hold Right ⌘/ })).toBeInTheDocument();
  });

  it("says how long to hold with the system's decimal mark", () => {
    setLocale("de-DE");
    backend();
    const held: Leader = { ...main, trigger: { key: "Tab", mode: "hold", holdMs: 350 } };
    showLeader({ leader: held, leaders: [held, code] });
    expect(screen.getByText("Hold Tab for 0,35 s anywhere to open this menu.")).toBeInTheDocument();
  });

  it("switches between Tap, Hold and Shortcut and sets how long to hold", async () => {
    const user = userEvent.setup();
    backend();
    const { onChange, rerender } = showLeader();
    const modes = screen.getByRole("radiogroup", { name: "How it opens" });
    expect(within(modes).getByRole("radio", { name: "Tap" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText(/Press and release the key on its own/)).toBeInTheDocument();
    await user.click(within(modes).getByRole("radio", { name: "Tap or hold" }));
    expect(onChange).toHaveBeenLastCalledWith({ ...main, trigger: { ...main.trigger, mode: "hold" } });
    await user.click(within(modes).getByRole("radio", { name: "Shortcut" }));
    expect(onChange).toHaveBeenLastCalledWith({ ...main, trigger: { ...main.trigger, mode: "shortcut", key: "" } });
    expect(screen.queryByLabelText("Hold for")).not.toBeInTheDocument();

    const held: Leader = { ...main, trigger: { key: "Tab", mode: "hold", holdMs: 350 } };
    rerender(
      <HostContext.Provider value={{ platform: "macos", wayland: false }}>
        <LeaderSettings leader={held} leaders={[held, code]} status={status} saved onChange={onChange} onRemove={() => {}} />
      </HostContext.Provider>,
    );
    expect(screen.getByText("Hold Tab for 0.35 s anywhere to open this menu.")).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Hold for"), { target: { value: "500" } });
    expect(onChange).toHaveBeenLastCalledWith({ ...held, trigger: { ...held.trigger, holdMs: 500 } });
    await user.click(screen.getByRole("radio", { name: "Shortcut" }));
    expect(onChange).toHaveBeenLastCalledWith({ ...held, trigger: { ...held.trigger, mode: "shortcut" } });
  });

  it("sets when key hints show", async () => {
    const user = userEvent.setup();
    backend();
    const { onChange, rerender } = showLeader();
    expect(screen.getByLabelText("Show after")).toHaveValue("2000");
    fireEvent.change(screen.getByLabelText("Show after"), { target: { value: "3000" } });
    expect(onChange).toHaveBeenLastCalledWith({ ...main, helpDelayMs: 3000 });
    await user.click(screen.getByRole("radio", { name: "Always" }));
    expect(onChange).toHaveBeenLastCalledWith({ ...main, helpMode: "always" });
    rerender(
      <HostContext.Provider value={{ platform: "macos", wayland: false }}>
        <LeaderSettings leader={{ ...main, helpMode: "never" }} leaders={[main, code]} status={status} saved onChange={onChange} onRemove={() => {}} />
      </HostContext.Provider>,
    );
    expect(screen.queryByLabelText("Show after")).not.toBeInTheDocument();
  });

  it("tries the saved leader, and says why it cannot try one with edits", async () => {
    const user = userEvent.setup();
    resetSettings({ autosave: false });
    const calls = backend();
    const { rerender } = showLeader();
    expect(screen.queryByText("Save Leader Cuts to try your changes.")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Try it" }));
    await waitFor(() => expect(calls).toContainEqual({ cmd: "leader_request", payload: { request: { kind: "open", leaderId: "main" } } }));

    rerender(
      <HostContext.Provider value={{ platform: "macos", wayland: false }}>
        <LeaderSettings leader={main} leaders={[main, code]} status={status} saved={false} onChange={() => {}} onRemove={() => {}} />
      </HostContext.Provider>,
    );
    expect(screen.getByRole("button", { name: "Try it" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Try it" })).toHaveAttribute("title", "Save Leader Cuts to try this leader.");
    expect(screen.getByText("Save Leader Cuts to try your changes.")).toBeInTheDocument();
    resetSettings();
  });

  it("says to finish the dialog, not to save, when changes save automatically", () => {
    resetSettings({ autosave: true });
    backend();
    showLeader({ saved: false, confirmLabel: "Add leader" });
    expect(screen.getByRole("button", { name: "Try it" })).toHaveAttribute("title", "Choose Add leader to save this leader, then try it.");
    expect(screen.getByText("Choose Add leader to save your changes, then try them.")).toBeInTheDocument();
    expect(screen.queryByText("Save Leader Cuts to try your changes.")).not.toBeInTheDocument();
    resetSettings();
  });

  it("shows a toast when Try it fails", async () => {
    const user = userEvent.setup();
    backend({
      leader_request: ({ request }) => {
        if (request.kind === "open") throw new Error("The overlay is not ready");
        return null;
      },
    });
    showLeader();
    await user.click(screen.getByRole("button", { name: "Try it" }));
    expect(await screen.findByText(/The overlay is not ready/)).toBeInTheDocument();
  });

  it("keeps focus on the remove controls while you confirm", async () => {
    const user = userEvent.setup();
    backend();
    showLeader();
    await user.click(screen.getByRole("button", { name: "Remove leader…" }));
    expect(screen.getByRole("button", { name: "Keep" })).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(screen.getByRole("button", { name: "Remove leader…" })).toHaveFocus();
  });

  it("removes a leader only after you confirm, and never the only one", async () => {
    const user = userEvent.setup();
    backend();
    const { onRemove, rerender } = showLeader();
    await user.click(screen.getByRole("button", { name: "Remove leader…" }));
    expect(screen.getByText("Remove Main and its menu?")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Keep" }));
    expect(onRemove).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Remove leader…" }));
    await user.click(screen.getByRole("button", { name: "Remove" }));
    expect(onRemove).toHaveBeenCalledOnce();

    rerender(
      <HostContext.Provider value={{ platform: "macos", wayland: false }}>
        <LeaderSettings leader={main} leaders={[main]} status={status} saved onChange={() => {}} onRemove={onRemove} />
      </HostContext.Provider>,
    );
    expect(screen.getByText("Your only leader can't be removed.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Remove leader…" })).not.toBeInTheDocument();
  });

  it("warns when two leaders share a key or a key cannot be used", () => {
    backend();
    const twin: Leader = { ...code, trigger: main.trigger };
    const { rerender } = showLeader({ leaders: [main, twin] });
    expect(screen.getByText("Another leader also uses Right ⌘. Change one of them.")).toBeInTheDocument();
    expect(bigKey()).toHaveClass("bad");
    const odd: Leader = { ...main, trigger: { key: "KeyA", mode: "tap", holdMs: 300 } };
    rerender(
      <HostContext.Provider value={{ platform: "macos", wayland: false }}>
        <LeaderSettings leader={odd} leaders={[odd, code]} status={status} saved onChange={() => {}} onRemove={() => {}} />
      </HostContext.Provider>,
    );
    expect(screen.getByText(/Tap and Hold work with keys this desktop can capture/)).toBeInTheDocument();
  });

  it("asks for Input Monitoring on macOS and opens Settings at Permissions", async () => {
    const user = userEvent.setup();
    const calls = backend({}, { accessibility: "allowed", inputMonitoring: "needed" });
    const { openSettings } = showLeader({ status: { ...status, error: "Nimble could not watch the keyboard." } });
    await user.click(await screen.findByRole("button", { name: "Allow it in Settings" }));
    expect(openSettings).toHaveBeenCalledWith("permissions");
    expect(calls).toContainEqual({ cmd: "runtime_request", payload: { request: { kind: "permissions" } } });
    expect(screen.getByRole("alert")).toHaveTextContent("Nimble could not watch the keyboard.");
  });

  it("disables Tap and Hold without the native backend", () => {
    backend();
    showLeader({ status: { ...status, nativeInput: false, nativeError: "No input device access." } }, { platform: "linux", wayland: false });
    expect(screen.getByRole("radio", { name: "Tap" })).toBeDisabled();
    expect(screen.getByRole("radio", { name: "Tap or hold" })).toHaveAttribute("title", "No input device access.");
    expect(screen.getByText("No input device access. Choose Shortcut to use this leader here.")).toBeInTheDocument();
  });

  it("explains Wayland's shortcuts and a missing portal", () => {
    backend();
    showLeader({ leader: code, leaders: [code], status: { ...status, nativeInput: false, portal: { state: "unavailable", reason: "No portal." } } }, { platform: "linux", wayland: true });
    expect(screen.getByRole("radio", { name: "Tap" })).toHaveAttribute("title", "Wayland can't watch for a tapped or held key");
    expect(screen.getByText(/Tap and Hold need X11/)).toBeInTheDocument();
    expect(screen.getByText(/Your desktop could not register the shortcuts/)).toBeInTheDocument();
  });

  it("on GNOME with the extension still needs the keyboard helper to tap or hold", () => {
    backend();
    const gnome: Host = { platform: "linux", wayland: false, waylandSession: true };
    const { unmount } = showLeader({ leader: code, leaders: [code], status: { ...status, nativeInput: false } }, gnome);
    expect(screen.getByRole("radio", { name: "Tap" })).toHaveAttribute("title", "Wayland can't watch for a tapped or held key");
    expect(screen.getByText(/Tap and Hold need X11/)).toBeInTheDocument();
    unmount();

    showLeader({ leader: code, leaders: [code], status: { ...status, nativeInput: true } }, gnome);
    expect(screen.getByRole("radio", { name: "Tap" })).toBeEnabled();
    expect(screen.queryByText(/Tap and Hold need X11/)).not.toBeInTheDocument();
  });

  it("records Tab while listening and leaves it to move focus otherwise", async () => {
    const user = userEvent.setup();
    backend();
    const outside = vi.fn();
    document.addEventListener("keydown", outside);
    try {
      const { onChange } = showLeader({ leader: { ...main, trigger: { ...main.trigger, mode: "hold" } } }, { platform: "linux", wayland: false });
      const tab = fireEvent.keyDown(bigKey(), { code: "Tab", key: "Tab" });
      fireEvent.keyUp(bigKey(), { code: "Tab", key: "Tab" });
      expect(tab).toBe(true);
      expect(outside).toHaveBeenCalledOnce();
      expect(onChange).not.toHaveBeenCalled();

      const key = await listen(user);
      expect(fireEvent.keyDown(key, { code: "Tab", key: "Tab" })).toBe(false);
      expect(outside).toHaveBeenCalledOnce();
      expect(onChange).toHaveBeenCalledWith({ ...main, trigger: { ...main.trigger, mode: "hold", key: "Tab" } });
      fireEvent.keyDown(await listen(user), { code: "Escape", key: "Escape" });
      expect(outside).toHaveBeenCalledOnce();
    } finally {
      document.removeEventListener("keydown", outside);
    }
  });

  it("offers Tab and the other native keys in one click for Tap and Hold", async () => {
    const user = userEvent.setup();
    backend();
    const { onChange, rerender } = showLeader();
    const quick = screen.getByRole("group", { name: "Or choose a key" });
    for (const name of ["Tab", "Space", "F12", "F19", "Right ⌘", "Right ⌥", "Right ⌃"]) {
      expect(within(quick).getByRole("button", { name })).toBeInTheDocument();
    }
    expect(within(quick).queryByRole("button", { name: "F20" })).not.toBeInTheDocument();
    expect(within(quick).getByRole("button", { name: "Right ⌘" })).toHaveAttribute("aria-pressed", "true");
    await user.click(within(quick).getByRole("button", { name: "Tab" }));
    expect(onChange).toHaveBeenLastCalledWith({ ...main, trigger: { ...main.trigger, key: "Tab" } });

    rerender(
      <HostContext.Provider value={{ platform: "linux", wayland: false }}>
        <LeaderSettings leader={code} leaders={[main, code]} status={status} saved onChange={onChange} />
      </HostContext.Provider>,
    );
    expect(screen.queryByRole("group", { name: "Or choose a key" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Remove leader…" })).not.toBeInTheDocument();
    expect(screen.queryByText("Your only leader can't be removed.")).not.toBeInTheDocument();

    rerender(
      <HostContext.Provider value={{ platform: "linux", wayland: false }}>
        <LeaderSettings leader={main} leaders={[main, code]} status={status} saved onChange={onChange} />
      </HostContext.Provider>,
    );
    const x11Keys = within(screen.getByRole("group", { name: "Or choose a key" }));
    for (const name of ["Tab", "Space", "Right Super", "Right Ctrl", "Right Alt", "Menu", "Insert", "Pause", "Scroll Lock", "F24"]) {
      expect(x11Keys.getByRole("button", { name })).toBeInTheDocument();
    }
  });

  it("records Right Alt on Windows and explains AltGr", async () => {
    const user = userEvent.setup();
    backend();
    const rightAlt = { ...main, trigger: { ...main.trigger, key: "AltRight" } };
    const { onChange } = showLeader({ leader: rightAlt }, { platform: "windows", wayland: false });
    expect(screen.getByText(/can take away AltGr/)).toBeInTheDocument();
    const key = await listen(user);
    fireEvent.keyDown(key, { code: "AltRight", key: "AltGraph", ctrlKey: true, altKey: true });
    expect(onChange).toHaveBeenCalledWith(rightAlt);
  });

  it("filters and rejects the key already used as Hyper", async () => {
    const user = userEvent.setup();
    backend();
    const hyper = { supported: true, enabled: true, key: "rightCommand" as const, active: true, error: null };
    const { onChange } = showLeader({ status: { ...status, hyper } }, { platform: "windows", wayland: false });
    const quick = within(screen.getByRole("group", { name: "Or choose a key" }));
    expect(quick.queryByRole("button", { name: "Right Win" })).not.toBeInTheDocument();
    const key = await listen(user);
    fireEvent.keyDown(key, { code: "MetaRight", key: "Meta", metaKey: true });
    expect(screen.getByRole("alert")).toHaveTextContent("Right Win is reserved for Hyper.");
    expect(onChange).not.toHaveBeenCalled();
  });

  it("records Caps Lock while it is the Hyper key, or says why not", async () => {
    const user = userEvent.setup();
    backend();
    const hyper = { supported: true, enabled: true, active: true, error: null };
    const { onChange } = showLeader({ status: { ...status, hyper } });
    await listen(user);
    await act(() => emit(CAPS_LOCK_EVENT));
    expect(onChange).toHaveBeenCalledExactlyOnceWith({ ...main, trigger: { ...main.trigger, key: "CapsLock" } });
    expect(bigKey()).toHaveAccessibleName(/Main leader key/);
    await act(() => emit(CAPS_LOCK_EVENT));
    expect(onChange).toHaveBeenCalledOnce();

    cleanup();
    const quick = showLeader({ status: { ...status, hyper: { ...hyper, quickPress: "escape" } } });
    await listen(user);
    await act(() => emit(CAPS_LOCK_EVENT));
    expect(screen.getByRole("alert")).toHaveTextContent("set Quick Press to Does Nothing");
    expect(quick.onChange).not.toHaveBeenCalled();
  });

  it("offers Caps Lock for Tap once Caps Lock as Hyper is on", async () => {
    const user = userEvent.setup();
    backend();
    const hyper = { supported: true, enabled: true, active: true, error: null };
    const { onChange } = showLeader({ status: { ...status, hyper } });
    const quick = screen.getByRole("group", { name: "Or choose a key" });
    await user.click(within(quick).getByRole("button", { name: "⇪ Caps Lock" }));
    expect(onChange).toHaveBeenLastCalledWith({ ...main, trigger: { ...main.trigger, key: "CapsLock" } });
    expect(screen.queryByRole("switch", { name: /Caps Lock/ })).not.toBeInTheDocument();
  });

  it("offers no native keys where Tap and Hold can't work, such as Wayland", () => {
    backend();
    showLeader({ status: { ...status, nativeInput: false } }, { platform: "linux", wayland: true });
    expect(screen.queryByRole("group", { name: "Or choose a key" })).not.toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Shortcut" })).toBeEnabled();
  });

  it("offers native keys on Wayland while the keyboard helper runs", () => {
    backend();
    showLeader({ status: { ...status, nativeInput: true } }, { platform: "linux", wayland: true });
    expect(screen.getByRole("group", { name: "Or choose a key" })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Tap" })).toBeEnabled();
  });

  it("focuses the control the dialogue asks for", () => {
    backend();
    const { rerender } = showLeader({ autoFocus: "key" });
    expect(bigKey()).toHaveAttribute("data-autofocus", "true");
    expect(screen.getByLabelText("Leader name")).not.toHaveAttribute("data-autofocus");
    rerender(
      <HostContext.Provider value={{ platform: "macos", wayland: false }}>
        <LeaderSettings leader={main} leaders={[main, code]} status={status} saved autoFocus="name" onChange={() => {}} />
      </HostContext.Provider>,
    );
    expect(screen.getByLabelText("Leader name")).toHaveAttribute("data-autofocus", "true");
  });

  it("warns that apps running as administrator may ignore keys", () => {
    backend();
    showLeader({ status: null }, { platform: "windows", wayland: false });
    expect(screen.getByText("Apps running as administrator may ignore keys Nimble passes back.")).toBeInTheDocument();
    expect(screen.getByText(/Tap and Hold aren't available on this desktop\. Choose Shortcut/)).toBeInTheDocument();
  });
});

const slack: MenuItem = {
  type: "action",
  key: "a",
  action: { id: "slack", label: "Slack", targets: { ...unavailableTargets(), linux: { type: "url", url: "https://slack.com" } } },
};
const desk: MenuItem = { type: "workspace", key: "d", label: "Launch workspace", profileId: "", mode: "activate" };
const tools: MenuItem = { type: "submenu", key: "m", label: "Tools", items: [slack] };
const owner: Leader = { ...code, items: [slack, desk, tools] };
const profiles: Profile[] = [
  { id: "desk", name: "Desk", items: [] },
  { id: "write", name: "Writing", items: [], layouts: [{ platform: "linux", displays: ["d"], placements: [{ id: "p", itemId: "i", title: "t", displayId: "d", rect: { x: 0, y: 0, width: 1, height: 1 } }] }] },
];

type ItemProps = Parameters<typeof ItemSettings>[0];

function showItem(props: Partial<ItemProps> = {}, host: Host = { platform: "linux", wayland: false }) {
  const onChange = vi.fn();
  const onDelete = vi.fn();
  const onOpen = vi.fn();
  const view = render(
    <HostContext.Provider value={host}>
      <ItemSettings item={slack} path={["a"]} leader={owner} siblings={owner.items} profiles={profiles} onChange={onChange} onDelete={onDelete} onOpen={onOpen} {...props} />
    </HostContext.Provider>,
  );
  return { onChange, onDelete, onOpen, ...view };
}

describe("ItemSettings", () => {
  const ghostty: MenuItem = {
    type: "action",
    key: "t",
    action: { id: "ghostty", label: "Ghostty", targets: { ...unavailableTargets(), macos: { type: "app", app: { kind: "bundleId", id: "com.mitchellh.ghostty" } } } },
  };
  const spaces = [{ id: "code", name: "Code" }, { id: "dev-tools", name: "Dev tools" }];
  const mac: Host = { platform: "macos", wayland: false };

  it("chooses the Workspace an Open app item opens on, Focused Workspace by default", async () => {
    const user = userEvent.setup();
    forgetInstalledApps();
    mockCommands({ workspace_request: () => [] });
    const { onChange } = showItem({ item: ghostty, path: ["t"], workspaces: spaces }, mac);
    const opensOn = screen.getByRole("combobox", { name: "Opens on" });
    expect(opensOn).toHaveTextContent("Focused Workspace");
    await user.click(opensOn);
    expect(within(screen.getByRole("listbox")).getAllByRole("option").map((option) => option.textContent)).toEqual(["Focused Workspace", "Code", "Dev tools"]);
    await user.click(screen.getByRole("option", { name: "Dev tools" }));
    expect(onChange).toHaveBeenLastCalledWith({ ...ghostty, opensOn: "dev-tools" });
  });

  it("clears Opens on back to the focused Workspace", async () => {
    const user = userEvent.setup();
    forgetInstalledApps();
    mockCommands({ workspace_request: () => [] });
    const { onChange } = showItem({ item: { ...ghostty, opensOn: "code" }, path: ["t"], workspaces: spaces }, mac);
    await choose(user, screen.getByRole("combobox", { name: "Opens on" }), "Focused Workspace");
    expect(onChange).toHaveBeenLastCalledWith(ghostty);
  });

  it("warns when Opens on names a Workspace that no longer exists", () => {
    forgetInstalledApps();
    mockCommands({ workspace_request: () => [] });
    showItem({ item: { ...ghostty, opensOn: "gone" }, path: ["t"], workspaces: spaces }, mac);
    const opensOn = screen.getByRole("combobox", { name: "Opens on" });
    expect(opensOn).toHaveAttribute("aria-invalid", "true");
    expect(opensOn).toHaveTextContent("Unknown Workspacegone");
    expect(opensOn).toHaveAccessibleDescription(/No Workspace has the ID “gone”. The app opens on the focused Workspace/);
  });

  it.each<[Host["platform"], Target]>([
    ["windows", { type: "app", app: { kind: "exe", path: "C:/Apps/Ghostty.exe" } }],
    ["linux", { type: "app", app: { kind: "desktopId", id: "ghostty.desktop" } }],
  ])("offers Opens on for an app cut on %s where Nimble can manage windows", async (platform, target) => {
    const user = userEvent.setup();
    forgetInstalledApps();
    mockCommands({ workspace_request: () => [] });
    const item: MenuItem = { ...ghostty, action: { id: "ghostty", label: "Ghostty", targets: { ...unavailableTargets(), [platform]: target } } };
    const host: Host = { platform, wayland: false };
    const { onChange, unmount } = showItem({ item, path: ["t"], workspaces: spaces }, host);
    await choose(user, screen.getByRole("combobox", { name: "Opens on" }), "Dev tools");
    expect(onChange).toHaveBeenLastCalledWith({ ...item, opensOn: "dev-tools" });
    unmount();
    showItem({ item, path: ["t"] }, host);
    expect(screen.queryByRole("combobox", { name: "Opens on" })).toBeNull();
  });

  it("hides Opens on for other kinds of item", () => {
    forgetInstalledApps();
    mockCommands({ workspace_request: () => [] });
    showItem({ workspaces: spaces }, mac);
    expect(screen.queryByRole("combobox", { name: "Opens on" })).toBeNull();
  });

  it("uses installed names for a picker choice and a typed local ID", async () => {
    const user = userEvent.setup();
    forgetInstalledApps();
    const app = { kind: "desktopId", id: "com.example.Password" } as const;
    mockCommands({ workspace_request: () => [{ name: "1Password", app }] });
    const item: MenuItem = { ...slack, action: { ...slack.action, label: "Open app", targets: { ...unavailableTargets(), linux: { type: "app", app: { kind: "desktopId", id: "" } } } } };
    const { onChange } = showItem({ item });
    await user.click(screen.getByRole("button", { name: /Choose from your apps/ }));
    await user.click(await screen.findByRole("option", { name: "1Password" }));
    await replaceText(user, screen.getByLabelText("Desktop entry ID on Linux (this computer)"), app.id);
    expect(onChange.mock.calls).toHaveLength(2);
    for (const [next] of onChange.mock.calls) expect(next).toMatchObject({ autoLabel: true, action: { label: "1Password" } });
    forgetInstalledApps();
  });

  it.each([
    [undefined, "Open website", "next.example", true],
    [undefined, "My site", "My site", false],
    [undefined, "Open app", "next.example", true],
    [undefined, "New menu", "next.example", true],
    [false, "Open website", "Open website", false],
    [true, "prior.example", "next.example", true],
  ] as const)("preserves ownership %s of %s across reload until a local edit", async (autoLabel, label, expected, follows) => {
    const user = userEvent.setup();
    const persisted = JSON.stringify({ ...slack, autoLabel, action: { ...slack.action, label } });
    const { onChange } = showItem({ item: JSON.parse(persisted) as MenuItem });
    expect(screen.getByLabelText("Label")).toHaveValue(label);
    expect(onChange).not.toHaveBeenCalled();
    await replaceText(user, screen.getByLabelText("Address on Linux (this computer)"), "https://next.example/?secret");
    expect(onChange.mock.lastCall?.[0]).toMatchObject({ autoLabel: follows, action: { label: expected } });
    await choose(user, screen.getByRole("combobox", { name: "Does" }), "Open menu");
    expect(onChange.mock.lastCall?.[0]).toMatchObject({ autoLabel: follows, label: follows ? "New menu" : label });
  });

  it("asks before changing what a menu with items does, and changes an empty one at once", async () => {
    const user = userEvent.setup();
    const { onChange, unmount } = showItem({ item: tools, path: ["m"] });
    const does = () => screen.getByRole("combobox", { name: "Does" });
    await choose(user, does(), "Open menu");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await choose(user, does(), "Open app");
    expect(screen.getByRole("alert")).toHaveTextContent("Changing what this menu does deletes everything in it.");
    expect(screen.getByRole("button", { name: "Keep" })).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(does()).toHaveFocus();
    expect(does()).toHaveTextContent("Open menu");
    expect(onChange).not.toHaveBeenCalled();

    await choose(user, does(), "Open app");
    await user.click(screen.getByRole("button", { name: "Change and delete 1 item" }));
    expect(onChange).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ type: "action", key: "m" }));
    unmount();

    const empty = showItem({ item: { ...tools, items: [] } as MenuItem, path: ["m"] });
    await choose(user, does(), "Open app");
    expect(empty.onChange).toHaveBeenCalledOnce();
  });

  it("records a new key and refuses the reserved ones", async () => {
    const user = userEvent.setup();
    const { onChange } = showItem();
    const key = screen.getByRole("button", { name: "Key a. Click, then press a new key." });
    fireEvent.keyDown(key, { key: "z" });
    fireEvent.keyUp(key, { key: "z" });
    expect(onChange).not.toHaveBeenCalled();
    await user.click(key);
    const listening = screen.getByRole("button", { name: "Listening. Press the key you want. Esc to stop." });
    expect(screen.getByText("Press the key you want. Esc to stop.")).toBeInTheDocument();
    fireEvent.keyDown(listening, { key: "Shift" });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    fireEvent.keyDown(listening, { key: "?" });
    expect(screen.getByRole("alert")).toHaveTextContent("Use a letter, number, symbol, F key, arrow or numpad key. Esc, ⌫ and ? are kept for every menu.");
    fireEvent.keyDown(listening, { key: "Backspace" });
    expect(screen.getByRole("alert")).toBeInTheDocument();
    fireEvent.keyDown(listening, { key: "Dead" });
    expect(screen.getByRole("alert")).toBeInTheDocument();
    fireEvent.keyDown(listening, { key: "z" });
    expect(onChange).toHaveBeenCalledWith({ ...slack, key: "z" });
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("records a key that adds an accent to the next letter", async () => {
    onTestFinished(() => rememberCharacters());
    rememberCharacters({ Quote: ["'", "\""] });
    const user = userEvent.setup();
    const { onChange } = showItem();
    await user.click(screen.getByRole("button", { name: /^Key a/ }));
    fireEvent.keyDown(screen.getByRole("button", { name: /^Listening/ }), { key: "Dead", code: "Quote" });
    expect(onChange).toHaveBeenCalledWith({ ...slack, key: "'" });
  });

  it("records the key pressed after a mouse click where the web view leaves the button unfocused", async () => {
    onTestFinished(leaveClickedButtonsUnfocused());
    const user = userEvent.setup();
    const { onChange } = showItem({}, mac);
    await user.click(screen.getByRole("button", { name: /^Key a/ }));
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("button", { name: /^Listening/ })).toBeNull();
    await user.click(screen.getByRole("button", { name: /^Key a/ }));
    await user.click(screen.getByRole("textbox", { name: "Label" }));
    expect(screen.queryByRole("button", { name: /^Listening/ })).toBeNull();
    await user.click(screen.getByRole("button", { name: /^Key a/ }));
    await user.keyboard("j");
    expect(onChange).toHaveBeenLastCalledWith({ ...slack, key: "j" });
  });

  it("records named keys, and a numpad digit apart from the top row", async () => {
    const user = userEvent.setup();
    const { onChange } = showItem();
    const record = async (event: { key: string; code?: string }) => {
      await user.click(screen.getByRole("button", { name: /^Key a/ }));
      fireEvent.keyDown(screen.getByRole("button", { name: /^Listening/ }), event);
    };
    await record({ key: "F5", code: "F5" });
    await record({ key: "Tab", code: "Tab" });
    await record({ key: " ", code: "Space" });
    await record({ key: "ArrowUp", code: "ArrowUp" });
    await record({ key: "5", code: "Numpad5" });
    await record({ key: "5", code: "Digit5" });
    await record({ key: "!", code: "Digit1" });
    expect(onChange.mock.calls.map(([item]) => (item as MenuItem).key)).toEqual(["F5", "Tab", "Space", "ArrowUp", "Numpad5", "5", "!"]);
  });

  it("ignores the held key that started recording", async () => {
    const user = userEvent.setup();
    const { onChange } = showItem({}, { platform: "windows", wayland: false });
    screen.getByRole("button", { name: /^Key a/ }).focus();
    await user.keyboard("{Enter}");
    const listening = screen.getByRole("button", { name: /^Listening/ });
    fireEvent.keyDown(listening, { key: "Enter", code: "Enter", repeat: true });
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.keyDown(listening, { key: "x", code: "KeyX" });
    expect(onChange).toHaveBeenCalledWith({ ...slack, key: "x" });
  });

  it("ignores the key held on Linux since recording started, and takes a fresh press that WebKit marks as a repeat", async () => {
    const user = userEvent.setup();
    const { onChange } = showItem({}, { platform: "linux", wayland: false });
    screen.getByRole("button", { name: /^Key a/ }).focus();
    await user.keyboard("{Enter>}");
    const listening = screen.getByRole("button", { name: /^Listening/ });
    fireEvent.keyDown(listening, { key: "Enter", code: "Enter" });
    expect(onChange).not.toHaveBeenCalled();
    fireEvent.keyDown(listening, { key: "x", code: "KeyX", repeat: true });
    expect(onChange).toHaveBeenCalledWith({ ...slack, key: "x" });
  });

  it("records the Workspace key a German keyboard types on Windows", async () => {
    const user = userEvent.setup();
    const { onChange } = showItem({ physicalKey: physicalMenuKey }, { platform: "windows", wayland: false });
    await user.click(screen.getByRole("button", { name: /^Key a/ }));
    fireEvent.keyDown(screen.getByRole("button", { name: /^Listening/ }), { key: "z", code: "KeyY", keyCode: 90 });
    expect(onChange).toHaveBeenCalledWith({ ...slack, key: "z" });
  });

  it("records the Workspace key a German keyboard types on Linux", async () => {
    const user = userEvent.setup();
    backend(german);
    const { onChange } = showItem({ physicalKey: physicalMenuKey }, { platform: "linux", wayland: false });
    await user.click(screen.getByRole("button", { name: /^Key a/ }));
    const listening = await screen.findByRole("button", { name: /^Listening/ });
    fireEvent.keyDown(listening, { key: "ö", code: "Semicolon" });
    expect(screen.getByRole("alert")).toHaveTextContent("Nimble can't use the ö key in a shortcut. Press another key.");
    fireEvent.keyDown(listening, { key: "z", code: "KeyY" });
    expect(onChange).toHaveBeenCalledWith({ ...slack, key: "z" });
  });

  it("names a named key for screen readers and prints it short", () => {
    showItem({ item: { ...slack, key: "PageUp" } }, { platform: "macos", wayland: false });
    expect(screen.getByRole("button", { name: "Key Page Up. Click, then press a new key." })).toHaveTextContent("⇞");
    expect(screen.getByLabelText("Key path")).toHaveTextContent("a");
  });

  it("stops recording on Esc and on blur", async () => {
    const user = userEvent.setup();
    const { onChange } = showItem();
    await user.click(screen.getByRole("button", { name: /^Key a/ }));
    fireEvent.keyDown(screen.getByRole("button", { name: /^Listening/ }), { key: "Escape" });
    expect(screen.getByRole("button", { name: /^Key a/ })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /^Key a/ }));
    await user.click(screen.getByRole("textbox", { name: "Label" }));
    expect(screen.getByRole("button", { name: /^Key a/ })).toBeInTheDocument();
    expect(onChange).not.toHaveBeenCalled();
  });

  it("marks a key another item in the menu uses", () => {
    showItem({ siblings: [slack, { ...desk, key: "a" }] });
    expect(screen.getByRole("alert")).toHaveTextContent("Another item in this menu uses “a”. Pick a different key.");
    expect(screen.getByRole("button", { name: /^Key a/ })).toHaveClass("bad");
  });

  it("edits an action's label and its target on this computer", async () => {
    const user = userEvent.setup();
    const { onChange } = showItem();
    await replaceText(user, screen.getByLabelText("Label"), "Chat");
    expect(onChange).toHaveBeenLastCalledWith({ ...slack, autoLabel: false, action: { ...slack.action, label: "Chat" } });
    await replaceText(user, screen.getByLabelText("Address on Linux (this computer)"), "https://chat.example");
    expect(onChange).toHaveBeenLastCalledWith({ ...slack, autoLabel: false, action: { ...slack.action, targets: { ...slack.action.targets, linux: { type: "url", url: "https://chat.example" } } } });
    expect(screen.queryByLabelText("macOS")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /Other computers/ })).not.toBeInTheDocument();
  });

  it("shows the fields for a key that is only set up on another computer", async () => {
    const user = userEvent.setup();
    const { onChange } = showItem({
      item: { ...slack, action: { ...slack.action, targets: { ...unavailableTargets(), macos: { type: "url", url: "https://slack.com" } } } },
    });
    expect(screen.getByRole("combobox", { name: "Does" })).toHaveTextContent("Open website");
    await replaceText(user, screen.getByLabelText("Address on Linux (this computer)"), "https://chat.example");
    expect(onChange.mock.lastCall?.[0].action.targets).toMatchObject({
      macos: { type: "url", url: "https://slack.com" },
      linux: { type: "url", url: "https://chat.example" },
    });
  });

  it("converts the item when Does changes", async () => {
    const user = userEvent.setup();
    const { onChange } = showItem();
    const does = screen.getByRole("combobox", { name: "Does" });
    expect(does).toHaveTextContent("Open website");
    await choose(user, does, "Open menu");
    expect(onChange).toHaveBeenLastCalledWith({ type: "submenu", key: "a", autoLabel: false, label: "Slack", items: [] });
  });

  it("groups what an item does into Open, Bench and Menu", async () => {
    const user = userEvent.setup();
    showItem();
    await user.click(screen.getByRole("combobox", { name: "Does" }));
    const list = screen.getByRole("listbox");
    expect(within(list).getAllByRole("option").map((option) => option.textContent)).toEqual([
      "Open app", "Open folder", "Open website", "Run command", "Paste a snippet", "Find a snippet",
      "Launch Bench", "Switch Bench", "Previous Bench", "Reapply Bench", "Rearrange windows",
      "Open menu",
    ]);
    expect(within(list).getByText("Open")).toBeInTheDocument();
    expect(within(list).getByText("Bench")).toBeInTheDocument();
    expect(within(list).getByText("Menu")).toBeInTheDocument();
    expect(within(list).getByRole("option", { name: "Open website" })).toHaveAttribute("aria-selected", "true");
  });

  it("renames an auto-labelled workspace item when Does switches between launch and rearrange", async () => {
    const user = userEvent.setup();
    const launchWrite: MenuItem = { type: "workspace", key: "w", autoLabel: true, label: "Launch Writing", profileId: "write", mode: "activate" };
    const rearrangeWrite: MenuItem = { ...launchWrite, mode: "restore", label: "Rearrange Writing" };
    const { onChange, rerender } = showItem({ item: launchWrite, path: ["w"] });
    await choose(user, screen.getByRole("combobox", { name: "Does" }), "Rearrange windows");
    expect(onChange).toHaveBeenLastCalledWith(rearrangeWrite);

    rerender(
      <HostContext.Provider value={{ platform: "linux", wayland: false }}>
        <ItemSettings item={rearrangeWrite} path={["w"]} leader={owner} siblings={owner.items} profiles={profiles} onChange={onChange} onDelete={() => {}} onOpen={() => {}} />
      </HostContext.Provider>,
    );
    await choose(user, screen.getByRole("combobox", { name: "Does" }), "Launch Bench");
    expect(onChange).toHaveBeenLastCalledWith(launchWrite);

    const unassigned: MenuItem = { ...desk, autoLabel: true };
    rerender(
      <HostContext.Provider value={{ platform: "linux", wayland: false }}>
        <ItemSettings item={unassigned} path={["d"]} leader={owner} siblings={owner.items} profiles={profiles} onChange={onChange} onDelete={() => {}} onOpen={() => {}} />
      </HostContext.Provider>,
    );
    await choose(user, screen.getByRole("combobox", { name: "Does" }), "Rearrange windows");
    expect(onChange).toHaveBeenLastCalledWith({ ...unassigned, mode: "restore", label: "Rearrange windows" });

    const custom: MenuItem = { ...launchWrite, autoLabel: false, label: "Focus" };
    rerender(
      <HostContext.Provider value={{ platform: "linux", wayland: false }}>
        <ItemSettings item={custom} path={["w"]} leader={owner} siblings={owner.items} profiles={profiles} onChange={onChange} onDelete={() => {}} onOpen={() => {}} />
      </HostContext.Provider>,
    );
    await choose(user, screen.getByRole("combobox", { name: "Does" }), "Rearrange windows");
    expect(onChange).toHaveBeenLastCalledWith({ ...custom, mode: "restore" });
  });

  it("hands a cleared label back to automatic naming", async () => {
    const user = userEvent.setup();
    const { onChange, rerender } = showItem({ item: { ...slack, autoLabel: false } });
    await replaceText(user, screen.getByLabelText("Label"), " ");
    const cleared = onChange.mock.lastCall?.[0] as MenuItem;
    expect(cleared).toMatchObject({ autoLabel: true, action: { label: " " } });
    const show = (item: MenuItem) =>
      rerender(
        <HostContext.Provider value={{ platform: "linux", wayland: false }}>
          <ItemSettings item={item} path={["a"]} leader={owner} siblings={owner.items} profiles={profiles} onChange={onChange} onDelete={() => {}} onOpen={() => {}} />
        </HostContext.Provider>,
      );
    show(cleared);
    await replaceText(user, screen.getByLabelText("Address on Linux (this computer)"), "https://chat.example/x");
    expect(onChange.mock.lastCall?.[0]).toMatchObject({ autoLabel: true, action: { label: "chat.example" } });

    show({ ...desk, autoLabel: false, label: "" });
    await choose(user, screen.getByRole("combobox", { name: "Bench" }), "Writing");
    expect(onChange).toHaveBeenLastCalledWith({ ...desk, autoLabel: true, profileId: "write", label: "Launch Writing" });
  });

  it("chooses a bench and names the item after it", async () => {
    const user = userEvent.setup();
    const { onChange, rerender } = showItem({ item: desk, path: ["d"] });
    const bench = screen.getByRole("combobox", { name: "Bench" });
    expect(bench).toHaveTextContent("Choose a Bench…");
    expect(bench).not.toHaveAttribute("aria-invalid");
    await choose(user, bench, "Writing");
    expect(onChange).toHaveBeenLastCalledWith({ ...desk, autoLabel: true, profileId: "write", label: "Launch Writing" });

    const named: MenuItem = { ...desk, label: "Focus", profileId: "desk" };
    rerender(
      <HostContext.Provider value={{ platform: "linux", wayland: false }}>
        <ItemSettings item={named} path={["d"]} leader={owner} siblings={owner.items} profiles={profiles} onChange={onChange} onDelete={() => {}} onOpen={() => {}} />
      </HostContext.Provider>,
    );
    await choose(user, screen.getByRole("combobox", { name: "Bench" }), "Writing");
    expect(onChange).toHaveBeenLastCalledWith({ ...named, autoLabel: false, profileId: "write" });
    await replaceText(user, screen.getByLabelText("Label"), "Deep work");
    expect(onChange).toHaveBeenLastCalledWith({ ...named, autoLabel: false, label: "Deep work" });
  });

  it("supports Switch Bench, Previous Bench and Reapply Bench items", () => {
    const switchItem: MenuItem = { type: "workspace", autoLabel: true, key: "s", label: "Switch Desk", profileId: "desk", mode: "switch" };
    const { rerender } = showItem({ item: switchItem, path: ["s"] });
    expect(screen.getByText("Opens missing apps and keeps open windows in place.")).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Bench" })).toHaveTextContent("Desk");

    const back: MenuItem = { type: "bench", autoLabel: true, key: "p", label: "Previous Bench", run: "back" };
    rerender(
      <HostContext.Provider value={{ platform: "linux", wayland: false }}>
        <ItemSettings item={back} path={["p"]} leader={owner} siblings={owner.items} profiles={profiles} onChange={vi.fn()} onDelete={() => {}} onOpen={() => {}} />
      </HostContext.Provider>,
    );
    expect(screen.queryByRole("combobox", { name: "Bench" })).not.toBeInTheDocument();
    expect(screen.getByText(/switches back/i)).toBeInTheDocument();

    const reapply: MenuItem = { type: "bench", autoLabel: true, key: "y", label: "Reapply Bench", run: "reapply" };
    rerender(
      <HostContext.Provider value={{ platform: "linux", wayland: false }}>
        <ItemSettings item={reapply} path={["y"]} leader={owner} siblings={owner.items} profiles={profiles} onChange={vi.fn()} onDelete={() => {}} onOpen={() => {}} />
      </HostContext.Provider>,
    );
    expect(screen.queryByRole("combobox", { name: "Bench" })).not.toBeInTheDocument();
    expect(screen.getByText(/current Bench/i)).toBeInTheDocument();
  });

  it("renames a rearrange item that followed its old bench, and flags benches without a layout", async () => {
    const user = userEvent.setup();
    const item: MenuItem = { type: "workspace", autoLabel: true, key: "r", label: "Rearrange Desk", profileId: "desk", mode: "restore" };
    const { onChange } = showItem({ item, path: ["r"] }, { platform: "linux", wayland: true });
    expect(screen.getByText("Moves windows that are already open. Nothing new opens.")).toBeInTheDocument();
    expect(screen.getByText("On Wayland this runs the Bench's compositor command.")).toBeInTheDocument();
    const bench = screen.getByRole("combobox", { name: "Bench" });
    expect(bench).toHaveTextContent("DeskNo layout");
    await user.click(bench);
    expect(screen.getByRole("option", { name: "Desk, No layout" })).toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: "Writing" }));
    expect(onChange).toHaveBeenLastCalledWith({ ...item, profileId: "write", label: "Rearrange Writing" });
  });

  it("says when a bench is missing or none exist", () => {
    const lost: MenuItem = { ...desk, profileId: "gone" };
    showItem({ item: lost, path: ["d"], profiles: [] });
    const bench = screen.getByRole("combobox", { name: "Bench" });
    expect(bench).toHaveTextContent("Missing Bench");
    expect(bench).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByText("Make a Bench first, then choose it here.")).toBeInTheDocument();
  });

  it("opens a menu and deletes it with its items after you confirm", async () => {
    const user = userEvent.setup();
    const { onOpen, onDelete } = showItem({ item: tools, path: ["m"] });
    expect(screen.getByText("Holds 1 item.")).toBeInTheDocument();
    await replaceText(user, screen.getByLabelText("Label"), "Kit");
    await user.click(screen.getByRole("button", { name: "Open menu" }));
    expect(onOpen).toHaveBeenCalledOnce();
    expect(screen.getByLabelText("Key path")).toHaveTextContent("Ctrl+Alt+Km");

    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Keep" }));
    expect(onDelete).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete with 1 item" }));
    expect(onDelete).toHaveBeenCalledOnce();
  });

  it("keeps focus on the delete controls while you confirm", async () => {
    const user = userEvent.setup();
    showItem();
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    expect(screen.getByRole("button", { name: "Keep" })).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(screen.getByRole("button", { name: "Delete…" })).toHaveFocus();
  });

  it("counts a menu's items and deletes a plain item", async () => {
    const user = userEvent.setup();
    const { onDelete } = showItem({ item: { ...tools, items: [slack, desk] }, path: ["m"], leader: { ...owner, trigger: { ...owner.trigger, key: "" } } });
    expect(screen.getByText("Holds 2 items.")).toBeInTheDocument();
    expect(screen.getByLabelText("Key path")).toHaveTextContent("—m");
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete with 2 items" }));
    expect(onDelete).toHaveBeenCalledOnce();
  });

  it("counts the items in nested menus too, as the tree does", async () => {
    const user = userEvent.setup();
    const { onDelete } = showItem({ item: { ...tools, items: [desk, tools] }, path: ["m"] });
    expect(screen.getByText("Holds 3 items.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete with 3 items" }));
    expect(onDelete).toHaveBeenCalledOnce();
  });

  it("says why an empty label is a problem, beside the field", () => {
    showItem({ item: { ...slack, action: { ...slack.action, label: " " } } });
    expect(screen.getByLabelText("Label")).toHaveAttribute("aria-invalid", "true");
    expect(screen.getByLabelText("Label")).toHaveAccessibleDescription("Give the action a label.");
    cleanup();
    showItem({ item: { ...tools, label: "" }, path: ["m"] });
    expect(screen.getByLabelText("Label")).toHaveAccessibleDescription("Give the menu a label.");
  });

  it("deletes an empty menu without counting", async () => {
    const user = userEvent.setup();
    const { onDelete } = showItem({ item: { ...tools, items: [] }, path: ["m"] });
    expect(screen.getByText("Holds 0 items.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete…" }));
    await user.click(screen.getByRole("button", { name: "Delete" }));
    expect(onDelete).toHaveBeenCalledOnce();
  });
});
