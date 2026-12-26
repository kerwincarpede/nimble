import { emit } from "@tauri-apps/api/event";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { LeadersContext, type Leaders } from "../leader/useLeaders";
import { WorkspacesContext, type SaveState } from "../workspace/useWorkspaces";
import type { LeaderConfig, LeaderStatus, PortalStatus } from "../leader/types";
import { CONFIG_CHANGED_EVENT, type KeyboardHelper, type RuntimeRequest } from "../runtime/api";
import type { ConfigSnapshot, Permissions, Platform } from "../runtime/types";
import type { ManagementStatus } from "../live-workspaces/api";
import { OLD_HYPRLAND, SWAY } from "../test/compositors";
import { mockCommands, type CommandCall } from "../test/mockCommands";
import type { SettingsSection } from "./openSettings";
import { HostContext, type Host } from "./platform";
import Settings from "./Settings";
import { ToastProvider } from "./toasts";
import { useUpdates, type Updates } from "./useUpdates";
import { THEME_EVENT, type Theme } from "./theme";
import type { TextSize } from "./useTextSize";

const SNAPSHOT: ConfigSnapshot = { folder: "/home/me/.config/nimble", revision: "r1", document: { version: 1, namespaces: {} }, recoveredFrom: null };

interface Backend {
  permissions?: Permissions | (() => Permissions);
  keyboardHelper?: KeyboardHelper;
  setKeyboardHelper?: (on: boolean) => KeyboardHelper;
  startAtLogin?: boolean;
  resumeAtLogin?: boolean;
  setStartAtLogin?: (enabled: boolean) => boolean;
  tray?: boolean;
  loginItemBlocked?: () => boolean;
  quit?: () => null;
  chooseFolder?: () => ConfigSnapshot | null;
  importConfig?: () => ConfigSnapshot | null;
  exported?: () => boolean;
  revealFolder?: () => null;
  vscode?: boolean;
  openFolderInVsCode?: () => null;
  revealLogsFolder?: () => null;
  load?: () => ConfigSnapshot;
  loginReason?: string;
  capabilities?: ManagementStatus["capabilities"];
}


function backend(options: Backend = {}): CommandCall[] {
  return mockCommands({
    app_info: () => ({ name: "Nimble", version: "0.4.0" }),
    live_workspace_request: ({ request }) => {
      if (request.kind !== "status") throw new Error(`Unexpected ${request.kind}`);
      return { ownership: "disabled", displays: [], loginManagementReason: options.loginReason, capabilities: options.capabilities };
    },
    runtime_request: ({ request }) => {
      switch (request.kind) {
        case "permissions": {
          const p = options.permissions ?? { accessibility: "notNeeded", inputMonitoring: "notNeeded" };
          return typeof p === "function" ? p() : p;
        }
        case "startAtLogin":
          return options.startAtLogin ?? false;
        case "setStartAtLogin":
          return options.setStartAtLogin ? options.setStartAtLogin(request.enabled) : request.enabled;
        case "resumeWindowManagementAtLogin":
          return options.resumeAtLogin ?? false;
        case "setResumeWindowManagementAtLogin":
          return request.enabled;
        case "background":
          return { tray: options.tray ?? true, loginItemBlocked: options.loginItemBlocked?.() ?? false };
        case "openLoginItems":
          return null;
        case "quit":
          return options.quit ? options.quit() : null;
        case "openPermission":
          return null;
        case "keyboardHelper":
          return options.keyboardHelper ?? { state: "off" };
        case "setKeyboardHelper":
          if (!options.setKeyboardHelper) throw new Error("Unexpected setKeyboardHelper");
          return options.setKeyboardHelper(request.on);
        case "load":
          return options.load ? options.load() : SNAPSHOT;
        case "chooseFolder":
          return options.chooseFolder ? options.chooseFolder() : null;
        case "import":
        case "importFolder":
          return options.importConfig ? options.importConfig() : null;
        case "openFile":
          return null;
        case "openFolderInVsCode":
          return options.openFolderInVsCode ? options.openFolderInVsCode() : null;
        case "vscode":
          return options.vscode ?? false;
        case "export":
          return options.exported ? options.exported() : true;
        case "revealFolder":
          return options.revealFolder ? options.revealFolder() : null;
        case "revealLogsFolder":
          return options.revealLogsFolder ? options.revealLogsFolder() : null;
        default:
          throw new Error(`Unexpected ${request.kind}`);
      }
    },
  });
}

function requests(calls: CommandCall[], kind: RuntimeRequest["kind"]): RuntimeRequest[] {
  return calls
    .map((call) => (call.payload as { request?: RuntimeRequest } | undefined)?.request)
    .filter((request): request is RuntimeRequest => request?.kind === kind);
}

function leaders(saved: LeaderConfig | null, status: LeaderStatus | null = null, dirty = false): Leaders {
  return {
    config: saved,
    saved,
    status,
    dirty,
    saving: false,
    changedOutside: false,
    error: null,
    recoveredFrom: null,
    edit: () => {},
    save: async () => true,
    discard: () => {},
    reload: () => {},
  };
}

function statusWith(portal: PortalStatus): LeaderStatus {
  return { error: null, suggestions: [], nativeInput: false, portal };
}

const SAVED: LeaderConfig = {
  leaders: [
    { id: "a", name: "Main", trigger: { key: "Control+Alt+Space", mode: "shortcut", holdMs: 300 }, helpMode: "delayed", helpDelayMs: 2000, items: [] },
    { id: "b", name: "Spare", trigger: { key: "", mode: "shortcut", holdMs: 300 }, helpMode: "delayed", helpDelayMs: 2000, items: [] },
  ],
};

interface Render {
  section?: SettingsSection;
  platform?: Platform;
  wayland?: boolean;
  waylandSession?: boolean;
  host?: Host;
  value?: Leaders;
  updates?: Partial<Updates>;
  textSize?: Partial<TextSize>;
  workspaceSave?: SaveState;
}

function textSizeValue(overrides: Partial<TextSize> = {}): TextSize {
  return { scale: 110, set: vi.fn(async () => null), step: vi.fn(async () => null), ...overrides };
}

function updatesValue(overrides: Partial<Updates> = {}): Updates {
  return {
    version: "0.4.0",
    channel: "stable",
    available: null,
    state: "done",
    error: null,
    installing: null,
    installError: null,
    dialog: false,
    check: vi.fn(async () => {}),
    setChannel: vi.fn(async () => {}),
    install: vi.fn(async () => {}),
    openDialog: vi.fn(),
    closeDialog: vi.fn(),
    ...overrides,
  };
}

function Harness({ start, onClose, updates, textSize }: { start: SettingsSection; onClose: () => void; updates: Updates; textSize: TextSize }) {
  const [section, setSection] = useState(start);
  return <Settings section={section} onSection={setSection} onClose={onClose} updates={updates} textSize={textSize} />;
}

function settings({ section = "general", platform = "linux", wayland = false, waylandSession, host, value = leaders(SAVED), updates: overrides, textSize: sizeOverrides, workspaceSave = { state: "saved" } }: Render = {}) {
  const updates = updatesValue(overrides);
  const textSize = textSizeValue(sizeOverrides);
  const onClose = vi.fn();
  render(
    <HostContext.Provider value={host ?? { platform, wayland, waylandSession }}>
      <LeadersContext.Provider value={value}>
        <WorkspacesContext.Provider value={{ snapshot: null, profiles: [], error: null, save: workspaceSave, change: () => {}, reload: async () => null, retry: () => {}, discard: async () => {}, hiddenRun: null, hideRun: () => {} }}>
          <ToastProvider>
            <Harness start={section} onClose={onClose} updates={updates} textSize={textSize} />
          </ToastProvider>
        </WorkspacesContext.Provider>
      </LeadersContext.Provider>
    </HostContext.Provider>,
  );
  return { onClose, updates, textSize };
}

function nav() {
  return screen.getByRole("navigation", { name: "Settings sections" });
}

describe("Settings", () => {
  it("opens on General, moves between sections and closes", async () => {
    const user = userEvent.setup();
    backend();
    const { onClose } = settings();
    const dialog = screen.getByRole("dialog", { name: "Settings" });
    expect(dialog.querySelector(".eyebrow")).toBeNull();
    expect(within(nav()).getByRole("button", { name: "General" })).toHaveAttribute("aria-current", "true");
    expect(screen.getByRole("heading", { name: "General" })).toBeInTheDocument();
    await user.click(within(nav()).getByRole("button", { name: "Updates" }));
    expect(screen.getByRole("heading", { name: "Updates" })).toBeInTheDocument();
    expect(within(nav()).getByRole("button", { name: "Updates" })).toHaveAttribute("aria-current", "true");
    await user.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("leaves the Workspace bar to its own page", () => {
    backend();
    settings({ platform: "macos" });
    expect(within(nav()).queryByRole("button", { name: "Workspace bar" })).not.toBeInTheDocument();
  });

  it("shows the version from the updates in About when the app's own is unknown", async () => {
    mockCommands({
      app_info: () => {
        throw new Error("no info");
      },
      runtime_request: ({ request }) => {
        if (request.kind === "permissions") throw new Error("no permissions");
        if (request.kind === "startAtLogin") throw new Error("unknown");
        if (request.kind === "background") throw new Error("unknown");
        throw new Error(`Unexpected ${request.kind}`);
      },
    });
    settings({ section: "about" });
    expect(await screen.findByText("0.4.0", { selector: ".about-ver" })).toBeInTheDocument();
  });

  describe("General", () => {
    it("turns Start at login on and off through the backend", async () => {
      const user = userEvent.setup();
      const calls = backend({ startAtLogin: true });
      settings({ platform: "windows" });
      const toggle = screen.getByRole("switch", { name: "Start at login" });
      await waitFor(() => expect(toggle).toHaveAttribute("aria-checked", "true"));
      expect(screen.getByText("Nimble starts quietly in the notification area when you log in.")).toBeInTheDocument();
      await user.click(toggle);
      await waitFor(() => expect(toggle).toHaveAttribute("aria-checked", "false"));
      expect(requests(calls, "setStartAtLogin")).toEqual([{ kind: "setStartAtLogin", enabled: false }]);
      expect(screen.queryByRole("switch", { name: "Resume window management at login" })).toBeNull();
      expect(requests(calls, "resumeWindowManagementAtLogin")).toEqual([]);
    });

    it("says that Nimble opens its window at login on a desktop without a tray", async () => {
      backend({ startAtLogin: true, tray: false });
      settings({ platform: "linux" });
      expect(await screen.findByText("Nimble opens its window when you log in, because this desktop has no tray.")).toBeInTheDocument();
      expect(screen.queryByText(/starts quietly/)).not.toBeInTheDocument();
    });

    it("says when macOS blocks Start at login and opens Login Items", async () => {
      const user = userEvent.setup();
      let blocked = true;
      const calls = backend({ startAtLogin: true, loginItemBlocked: () => blocked });
      settings({ platform: "macos" });
      const reason = "Nimble is turned off under Login Items in System Settings, so macOS won’t start it when you log in.";
      expect(await screen.findByText(reason)).toBeVisible();
      expect(screen.getByRole("switch", { name: "Start at login" })).toHaveAccessibleDescription(reason);
      await user.click(screen.getByRole("button", { name: "Open Login Items" }));
      expect(requests(calls, "openLoginItems")).toEqual([{ kind: "openLoginItems" }]);

      blocked = false;
      fireEvent.focus(window);
      await waitFor(() => expect(screen.queryByText(reason)).not.toBeInTheDocument());
      expect(screen.queryByRole("button", { name: "Open Login Items" })).not.toBeInTheDocument();
    });

    it("doesn't mention Login Items while Start at login is off", async () => {
      const calls = backend({ startAtLogin: false, loginItemBlocked: () => true });
      settings({ platform: "macos" });
      await waitFor(() => expect(requests(calls, "background")).toHaveLength(1));
      await waitFor(() => expect(screen.getByRole("switch", { name: "Start at login" })).toBeEnabled());
      expect(screen.queryByRole("button", { name: "Open Login Items" })).not.toBeInTheDocument();
    });

    it("says that Nimble starts quietly at login on Linux with a tray", async () => {
      const calls = backend({ startAtLogin: true, tray: true });
      settings({ platform: "linux" });
      await waitFor(() => expect(requests(calls, "background")).toHaveLength(1));
      expect(screen.getByText("Nimble starts quietly in the tray when you log in.")).toBeInTheDocument();
    });

    it("waits for Start at login before offering it or saying to turn it on", async () => {
      backend({ startAtLogin: true });
      settings({ platform: "macos" });
      expect(screen.getByRole("switch", { name: "Start at login" })).toBeDisabled();
      expect(screen.queryByText("Turn on Start at login to use this setting.")).not.toBeInTheDocument();
      await waitFor(() => expect(screen.getByRole("switch", { name: "Start at login" })).toBeEnabled());
      expect(screen.getByRole("switch", { name: "Start at login" })).toHaveAttribute("aria-checked", "true");
    });

    it("can change the resume preference only while Start at login is on", async () => {
      const user = userEvent.setup();
      const calls = backend();
      settings({ platform: "macos" });
      const start = screen.getByRole("switch", { name: "Start at login" });
      const resume = screen.getByRole("switch", { name: "Resume window management at login" });
      expect(resume).toBeDisabled();
      await waitFor(() => expect(resume).toHaveAccessibleDescription("Turn on Start at login to use this setting."));
      await user.click(resume);
      expect(requests(calls, "setResumeWindowManagementAtLogin")).toEqual([]);

      await user.click(start);
      await waitFor(() => expect(resume).toBeEnabled());
      expect(resume).not.toHaveAccessibleDescription();
      expect(resume).toHaveAttribute("aria-checked", "false");

      await user.click(resume);
      await waitFor(() => expect(resume).toHaveAttribute("aria-checked", "true"));
      await user.click(start);
      await waitFor(() => expect(resume).toBeDisabled());
      expect(resume).toHaveAttribute("aria-checked", "true");
      expect(requests(calls, "setStartAtLogin")).toEqual([
        { kind: "setStartAtLogin", enabled: true },
        { kind: "setStartAtLogin", enabled: false },
      ]);
      expect(requests(calls, "setResumeWindowManagementAtLogin")).toEqual([
        { kind: "setResumeWindowManagementAtLogin", enabled: true },
      ]);
    });

    it.each<Platform>(["windows", "linux"])("offers the resume preference on %s once it can manage windows", async (platform) => {
      const user = userEvent.setup();
      const calls = backend({ startAtLogin: true, capabilities: { management: true } });
      settings({ platform });
      const resume = await screen.findByRole("switch", { name: "Resume window management at login" });
      expect(screen.getByText(/management is on or off as you left it/)).toBeVisible();
      await waitFor(() => expect(resume).toBeEnabled());
      await user.click(resume);
      await waitFor(() => expect(resume).toHaveAttribute("aria-checked", "true"));
      expect(requests(calls, "setResumeWindowManagementAtLogin")).toEqual([
        { kind: "setResumeWindowManagementAtLogin", enabled: true },
      ]);
    });

    it("says why management stayed off when Nimble started", async () => {
      backend({ loginReason: "Another window manager was running: AeroSpace." });
      settings({ platform: "macos" });
      expect(await screen.findByText(/Management stayed off when Nimble started\. Another window manager was running: AeroSpace\./))
        .toBeInTheDocument();
    });

    it("loads this Mac's saved resume preference when Start at login is off", async () => {
      backend({ resumeAtLogin: true });
      settings({ platform: "macos" });
      await waitFor(() => expect(screen.getByRole("switch", { name: "Resume window management at login" }))
        .toHaveAttribute("aria-checked", "true"));
      expect(screen.getByRole("switch", { name: "Start at login" })).toHaveAttribute("aria-checked", "false");
    });

    it("says why Start at login could not change", async () => {
      const user = userEvent.setup();
      backend({
        setStartAtLogin: () => {
          throw new Error("The login items list is locked");
        },
      });
      settings();
      await user.click(screen.getByRole("switch", { name: "Start at login" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("The login items list is locked");
      expect(screen.getByRole("switch", { name: "Start at login" })).toHaveAttribute("aria-checked", "false");
    });

    it("clears the reason once Start at login changes on a later try", async () => {
      const user = userEvent.setup();
      const setStartAtLogin = vi.fn((enabled: boolean) => enabled).mockImplementationOnce(() => {
        throw new Error("The login items list is locked");
      });
      backend({ setStartAtLogin });
      settings();
      await user.click(screen.getByRole("switch", { name: "Start at login" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("The login items list is locked");
      await user.click(screen.getByRole("switch", { name: "Start at login" }));
      await waitFor(() => expect(screen.getByRole("switch", { name: "Start at login" })).toHaveAttribute("aria-checked", "true"));
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });

    it("explains where Nimble keeps running, with or without a tray", async () => {
      backend({ tray: false });
      settings({ platform: "macos" });
      expect(await screen.findByText("Nimble keeps running so your leaders keep working. Open Nimble again to come back.")).toBeInTheDocument();
    });

    it("names the tray when there is one", async () => {
      backend({ tray: true });
      settings({ platform: "macos" });
      expect(await screen.findByText("Nimble keeps running in the menu bar so your leaders keep working.")).toBeInTheDocument();
    });

    it("leaves quitting to the tray or menu bar", () => {
      backend();
      settings();
      expect(screen.queryByRole("button", { name: "Quit Nimble" })).not.toBeInTheDocument();
    });
  });

  describe("Permissions", () => {
    it("on macOS shows what is needed, opens System Settings and rechecks", async () => {
      const user = userEvent.setup();
      let permissions: Permissions = { accessibility: "needed", inputMonitoring: "allowed" };
      const calls = backend({ permissions: () => permissions });
      settings({ platform: "macos", section: "permissions" });
      expect(screen.getByText("What macOS needs to allow before Nimble can do its job.")).toBeInTheDocument();
      await waitFor(() => expect(within(nav()).getByRole("button", { name: "Permissions, needs attention" }).querySelector(".pip")).toBeInTheDocument());
      const accessibility = screen.getByText("Accessibility").closest(".set-row") as HTMLElement;
      const input = screen.getByText("Input Monitoring").closest(".set-row") as HTMLElement;
      expect(within(accessibility).getByText("Needed")).toBeInTheDocument();
      expect(within(input).getByText("Allowed")).toBeInTheDocument();
      expect(within(input).queryByRole("button")).not.toBeInTheDocument();

      permissions = { accessibility: "allowed", inputMonitoring: "allowed" };
      await user.click(within(accessibility).getByRole("button", { name: "Open System Settings for Accessibility" }));
      await waitFor(() => expect(within(accessibility).getByText("Allowed")).toBeInTheDocument());
      expect(requests(calls, "openPermission")).toEqual([{ kind: "openPermission", which: "accessibility" }]);
      expect(within(nav()).getByRole("button", { name: "Permissions" }).querySelector(".pip")).not.toBeInTheDocument();
    });

    it("on macOS waits for the check instead of saying a permission is needed", async () => {
      backend({ permissions: { accessibility: "allowed", inputMonitoring: "allowed" } });
      settings({ platform: "macos", section: "permissions" });
      const accessibility = screen.getByText("Accessibility").closest(".set-row") as HTMLElement;
      expect(within(accessibility).getByText("Checking…")).toBeInTheDocument();
      expect(within(accessibility).queryByText("Needed")).not.toBeInTheDocument();
      expect(within(accessibility).queryByRole("button")).not.toBeInTheDocument();
      expect(await within(accessibility).findByText("Allowed")).toBeInTheDocument();
    });

    it("on macOS shows Input Monitoring as allowed when this Mac doesn't ask for it", async () => {
      backend({ permissions: { accessibility: "allowed", inputMonitoring: "notNeeded" } });
      settings({ platform: "macos", section: "permissions" });
      const input = screen.getByText("Input Monitoring").closest(".set-row") as HTMLElement;
      expect(await within(input).findByText("Allowed")).toBeInTheDocument();
      expect(within(input).queryByRole("button")).not.toBeInTheDocument();
      expect(within(input).queryByText("Needed")).not.toBeInTheDocument();
    });

    it("rechecks when the window comes back into focus", async () => {
      let permissions: Permissions = { accessibility: "allowed", inputMonitoring: "needed" };
      backend({ permissions: () => permissions });
      settings({ platform: "macos", section: "permissions" });
      const input = screen.getByText("Input Monitoring").closest(".set-row") as HTMLElement;
      await waitFor(() => expect(within(screen.getByText("Accessibility").closest(".set-row") as HTMLElement).getByText("Allowed")).toBeInTheDocument());
      expect(within(input).getByText("Needed")).toBeInTheDocument();
      permissions = { accessibility: "allowed", inputMonitoring: "allowed" };
      fireEvent.focus(window);
      await waitFor(() => expect(within(input).getByText("Allowed")).toBeInTheDocument());
    });

    it("says why System Settings could not open", async () => {
      const user = userEvent.setup();
      mockCommands({
        app_info: () => ({ name: "Nimble", version: "0.4.0" }),
        runtime_request: ({ request }) => {
          if (request.kind === "permissions") return { accessibility: "needed", inputMonitoring: "needed" };
          if (request.kind === "openPermission") throw new Error("System Settings is not available");
          throw new Error(`Unexpected ${request.kind}`);
        },
      });
      settings({ platform: "macos", section: "permissions" });
      const input = screen.getByText("Input Monitoring").closest(".set-row") as HTMLElement;
      await user.click(await within(input).findByRole("button", { name: "Open System Settings for Input Monitoring" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("System Settings is not available");
    });

    it("clears the reason once System Settings opens on a later try", async () => {
      const user = userEvent.setup();
      let opens = 0;
      mockCommands({
        app_info: () => ({ name: "Nimble", version: "0.4.0" }),
        runtime_request: ({ request }) => {
          if (request.kind === "permissions") return { accessibility: "needed", inputMonitoring: "needed" };
          if (request.kind === "openPermission") {
            opens += 1;
            if (opens === 1) throw new Error("System Settings is not available");
            return null;
          }
          throw new Error(`Unexpected ${request.kind}`);
        },
      });
      settings({ platform: "macos", section: "permissions" });
      const input = screen.getByText("Input Monitoring").closest(".set-row") as HTMLElement;
      await user.click(await within(input).findByRole("button", { name: "Open System Settings for Input Monitoring" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("System Settings is not available");
      await user.click(within(input).getByRole("button", { name: "Open System Settings for Input Monitoring" }));
      await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
      expect(opens).toBe(2);
    });

    it("on Windows has nothing to allow", () => {
      backend();
      settings({ platform: "windows", section: "permissions" });
      expect(screen.getByText("Nothing to allow")).toBeInTheDocument();
      expect(screen.getByText(/Windows doesn't ask for permissions/)).toBeInTheDocument();
      expect(screen.getByText("Ready")).toBeInTheDocument();
    });

    it("on Linux X11 has nothing to allow", () => {
      backend();
      settings({ platform: "linux", section: "permissions" });
      expect(screen.getByText("Nothing to allow")).toBeInTheDocument();
      expect(screen.getByText("X11 doesn't ask for permissions. Tap, Hold and shortcuts all work here.")).toBeInTheDocument();
    });

    it.each([
      [{ state: "bound" } as PortalStatus, "Wayland session. Your desktop registered Ctrl+Alt+Space for Nimble. Change shortcuts in your desktop's keyboard settings.", "Approved"],
      [{ state: "pending" } as PortalStatus, "Wayland session. Approve the shortcuts in your desktop's prompt.", null],
      [{ state: "unavailable", reason: "No portal service." } as PortalStatus, "Wayland session. Your desktop could not register the shortcuts. No portal service.", "Not available"],
      [{ state: "notUsed" } as PortalStatus, "Wayland session. Nimble asks your desktop to register each leader's shortcut.", null],
    ])("on Wayland explains the shortcuts portal when it is %o", (portal, text, pill) => {
      backend();
      settings({ platform: "linux", wayland: true, section: "permissions", value: leaders(SAVED, statusWith(portal)) });
      expect(screen.getByText("Shortcuts portal")).toBeInTheDocument();
      expect(screen.getByText(text)).toBeInTheDocument();
      if (pill) expect(screen.getByText(pill)).toBeInTheDocument();
      else expect(screen.queryByText(/Approved|Not available/)).not.toBeInTheDocument();
      expect(screen.getByText("nimble --leader")).toBeInTheDocument();
    });

    it("says whether Nimble can manage windows on this compositor", () => {
      backend();
      settings({ host: SWAY, section: "permissions" });
      expect(screen.getByText("Shortcuts portal")).toBeInTheDocument();
      const ready = screen.getByText("Windows on Sway").closest(".set-row") as HTMLElement;
      expect(within(ready).getByText("Ready")).toBeInTheDocument();
      expect(within(ready).getByText(/Nothing to allow/)).toBeInTheDocument();
      cleanup();
      settings({ host: OLD_HYPRLAND, section: "permissions" });
      const missing = screen.getByText("Windows on Hyprland").closest(".set-row") as HTMLElement;
      expect(within(missing).getByText("Not available")).toBeInTheDocument();
      expect(within(missing).getByText(/0\.55 or later with a Lua config\. This is Hyprland 0\.54/)).toBeInTheDocument();
    });

    it("on Wayland lists three registered keys as a sentence", () => {
      backend();
      const leader = SAVED.leaders[0];
      const three = { leaders: ["F5", "F6", "F7"].map((key, index) => ({ ...leader, id: key, name: `Leader ${index}`, trigger: { ...leader.trigger, key } })) };
      settings({ platform: "linux", wayland: true, section: "permissions", value: leaders(three, statusWith({ state: "bound" })) });
      expect(screen.getByText(/registered F5, F6 and F7 for Nimble\./)).toBeInTheDocument();
    });

    it("on Wayland says your leaders when none has a key", () => {
      backend();
      settings({ platform: "linux", wayland: true, section: "permissions", value: leaders({ leaders: [] }, statusWith({ state: "bound" })) });
      expect(screen.getByText(/registered your leaders for Nimble/)).toBeInTheDocument();
    });

    it("on Wayland explains what the keyboard helper reads before turning it on, then removes it", async () => {
      const user = userEvent.setup();
      const changes: boolean[] = [];
      const calls = backend({ setKeyboardHelper: (on) => {
        changes.push(on);
        return on ? { state: "on" } : { state: "off" };
      } });
      settings({ platform: "linux", wayland: true, section: "permissions", value: leaders(SAVED, statusWith({ state: "bound" })) });
      expect(screen.getByText("Keyboard helper")).toBeInTheDocument();
      expect(screen.getByText(/can read every key you type on every keyboard/)).toBeInTheDocument();
      expect(screen.getByText(/Hold both Shift keys and Escape/)).toBeInTheDocument();
      await user.click(await screen.findByRole("button", { name: "Turn on the keyboard helper" }));
      expect(await screen.findByText("On")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Remove the keyboard helper" })).toHaveFocus();
      await user.click(screen.getByRole("button", { name: "Remove the keyboard helper" }));
      expect(await screen.findByRole("button", { name: "Turn on the keyboard helper" })).toHaveFocus();
      expect(changes).toEqual([true, false]);
      expect(requests(calls, "setKeyboardHelper")).toHaveLength(2);
    });

    it("on Wayland says why the keyboard helper isn't available, and shows a refused prompt", async () => {
      const user = userEvent.setup();
      backend({ keyboardHelper: { state: "unavailable", reason: "The keyboard helper needs systemd, which this system doesn't use." } });
      settings({ platform: "linux", wayland: true, section: "permissions", value: leaders(SAVED, statusWith({ state: "bound" })) });
      expect(await screen.findByText("The keyboard helper needs systemd, which this system doesn't use.")).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Turn on the keyboard helper" })).not.toBeInTheDocument();
      cleanup();

      backend({ setKeyboardHelper: () => { throw new Error("The system didn't allow the change."); } });
      settings({ platform: "linux", wayland: true, section: "permissions", value: leaders(SAVED, statusWith({ state: "bound" })) });
      await user.click(await screen.findByRole("button", { name: "Turn on the keyboard helper" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("The system didn't allow the change.");
      expect(screen.getByRole("button", { name: "Turn on the keyboard helper" })).toBeEnabled();
    });

    it("on GNOME with the extension still shows the portal and the extension", async () => {
      backend();
      render(
        <HostContext.Provider value={{ platform: "linux", wayland: false, waylandSession: true }}>
          <LeadersContext.Provider value={leaders(SAVED, statusWith({ state: "bound" }))}>
            <ToastProvider>
              <Harness start="permissions" onClose={vi.fn()} updates={updatesValue()} textSize={textSizeValue()} />
            </ToastProvider>
          </LeadersContext.Provider>
        </HostContext.Provider>,
      );
      expect(screen.getByText("Shortcuts portal")).toBeInTheDocument();
      expect(screen.queryByText("Nothing to allow")).not.toBeInTheDocument();
    });

    it("on Wayland copes before the status loads", () => {
      backend();
      settings({ platform: "linux", wayland: true, section: "permissions", value: leaders(null, null) });
      expect(screen.getByText("Wayland session. Nimble asks your desktop to register each leader's shortcut.")).toBeInTheDocument();
    });
  });

  describe("Configuration", () => {
    it("shows the folder and reveals it in the file manager", async () => {
      const user = userEvent.setup();
      const calls = backend();
      settings({ platform: "macos", section: "configuration" });
      expect(await screen.findByText("/home/me/.config/nimble")).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Show in Finder" }));
      await waitFor(() => expect(requests(calls, "revealFolder")).toHaveLength(1));
    });

    it("says why saving is paused when the configuration can't be upgraded", async () => {
      const reason = "Nimble couldn't upgrade your configuration to the current format, so it saves nothing until it can. tiling.toml has a mistake on line 2, column 1: expected a table.";
      backend({ load: () => ({ ...SNAPSHOT, upgradeError: reason, recoveredFrom: "tiling.toml has a mistake." }) });
      settings({ section: "configuration" });
      expect(await screen.findByRole("alert")).toHaveTextContent("so it saves nothing until it can");
      expect(screen.getByRole("alert")).toHaveTextContent("tiling.toml has a mistake on line 2");
      const text = screen.getByText((_, element) => element?.tagName === "SPAN" && element.textContent === reason);
      expect(text.parentElement).toBe(screen.getByRole("alert"));
      expect(within(text).getByText("tiling.toml", { selector: "code" })).toBeInTheDocument();
    });

    it("changes the folder and says so", async () => {
      const user = userEvent.setup();
      const calls = backend({ chooseFolder: () => ({ ...SNAPSHOT, folder: "/home/me/Sync/nimble", revision: "r2" }) });
      settings({ section: "configuration" });
      await screen.findByText("/home/me/.config/nimble");
      await user.click(screen.getByRole("button", { name: "Change…" }));
      expect(await screen.findByText("/home/me/Sync/nimble")).toBeInTheDocument();
      expect(screen.getByText("Configuration folder changed")).toBeInTheDocument();
      expect(requests(calls, "chooseFolder")).toHaveLength(1);
    });

    it("keeps the folder when choosing is cancelled", async () => {
      const user = userEvent.setup();
      backend({ chooseFolder: () => null });
      settings({ section: "configuration" });
      await screen.findByText("/home/me/.config/nimble");
      await user.click(screen.getByRole("button", { name: "Change…" }));
      await waitFor(() => expect(screen.getByText("/home/me/.config/nimble")).toBeInTheDocument());
      expect(screen.queryByText("Configuration folder changed")).not.toBeInTheDocument();
    });

    it("imports based on the loaded revision, then on the imported one", async () => {
      const user = userEvent.setup();
      let revision = 1;
      const calls = backend({
        importConfig: () => {
          revision += 1;
          return { ...SNAPSHOT, revision: `r${revision}` };
        },
      });
      settings({ section: "configuration" });
      await screen.findByText("/home/me/.config/nimble");
      await user.click(screen.getByRole("button", { name: "Import…" }));
      expect(await screen.findByText("Configuration imported")).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Import…" }));
      await waitFor(() => expect(requests(calls, "import")).toHaveLength(2));
      expect(requests(calls, "import")).toEqual([{ kind: "import", basedOn: "r1" }, { kind: "import", basedOn: "r2" }]);
    });

    it.each<Platform>(["macos", "windows", "linux"])("does not expose computer naming on %s", async (platform) => {
      const calls = backend();
      settings({ section: "general", platform });
      await waitFor(() => expect(requests(calls, "background")).toHaveLength(1));
      expect(screen.queryByText("Computer name")).not.toBeInTheDocument();
      expect(screen.queryByRole("textbox", { name: "Computer name" })).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Rename" })).not.toBeInTheDocument();
    });

    it("keeps the files and imports usable while a workspace save is refused, but not while one is pending", async () => {
      backend();
      settings({ section: "configuration", workspaceSave: { state: "failed", message: "workspaces.toml has a mistake." } });
      expect(await screen.findByRole("button", { name: "Open settings.toml in editor" })).toBeEnabled();
      await waitFor(() => expect(screen.getByRole("button", { name: "Import…" })).toBeEnabled());
      cleanup();
      backend();
      settings({ section: "configuration", workspaceSave: { state: "saving" } });
      expect(await screen.findByRole("button", { name: "Open settings.toml in editor" })).toBeDisabled();
    });

    it("offers a single entry point for editing configuration", async () => {
      backend();
      settings({ section: "configuration" });
      expect(await screen.findByRole("button", { name: "Open settings.toml in editor" })).toBeEnabled();
      expect(screen.queryByRole("button", { name: "Open workspaces.toml in editor" })).not.toBeInTheDocument();
    });

    it("imports on the revision after a change, such as one made in an editor", async () => {
      const user = userEvent.setup();
      let revision = "r1";
      const calls = backend({ load: () => ({ ...SNAPSHOT, revision }), importConfig: () => ({ ...SNAPSHOT, revision: "r3" }) });
      settings({ section: "configuration" });
      await screen.findByText("/home/me/.config/nimble");
      revision = "r2";
      await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "r2", file: "tiling" }));
      await waitFor(() => expect(requests(calls, "load")).toHaveLength(2));
      await user.click(screen.getByRole("button", { name: "Import…" }));
      await waitFor(() => expect(requests(calls, "import")).toEqual([{ kind: "import", basedOn: "r2" }]));
    });

    it("imports a folder and opens a file in the editor", async () => {
      const user = userEvent.setup();
      const calls = backend({ importConfig: () => ({ ...SNAPSHOT, revision: "r2" }) });
      settings({ section: "configuration" });
      await user.click(await screen.findByRole("button", { name: "Open settings.toml in editor" }));
      await waitFor(() => expect(requests(calls, "openFile")).toEqual([{ kind: "openFile", file: "settings" }]));
      await user.click(screen.getByRole("button", { name: "Import folder…" }));
      expect(await screen.findByText("Configuration imported")).toBeInTheDocument();
      expect(requests(calls, "importFolder")).toEqual([{ kind: "importFolder", basedOn: "r1" }]);
      expect(screen.getByText("settings.toml")).toBeInTheDocument();
    });

    it("opens files in VS Code, and the folder too, when VS Code is installed", async () => {
      const user = userEvent.setup();
      const calls = backend({ vscode: true });
      settings({ section: "configuration" });
      await user.click(await screen.findByRole("button", { name: "Open settings.toml in VS Code" }));
      await waitFor(() => expect(requests(calls, "openFile")).toEqual([{ kind: "openFile", file: "settings" }]));
      expect(screen.queryByRole("button", { name: "Open settings.toml in editor" })).not.toBeInTheDocument();
      expect(screen.getAllByText(/^Open (folder )?in VS Code$/).map((label) => label.textContent)).toEqual(["Open folder in VS Code", "Open in VS Code"]);
      await user.click(screen.getByRole("button", { name: "Open folder in VS Code" }));
      await waitFor(() => expect(requests(calls, "openFolderInVsCode")).toEqual([{ kind: "openFolderInVsCode" }]));
    });

    it("offers VS Code only when it is installed, and no in-app code editor", async () => {
      const calls = backend({ vscode: false });
      settings({ section: "configuration" });
      await screen.findByRole("button", { name: "Open settings.toml in editor" });
      await waitFor(() => expect(requests(calls, "vscode")).toHaveLength(1));
      expect(screen.queryByRole("button", { name: "Open folder in VS Code" })).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: /as code/ })).not.toBeInTheDocument();
    });

    it("says why opening the folder in VS Code failed", async () => {
      const user = userEvent.setup();
      backend({ vscode: true, openFolderInVsCode: () => { throw new Error("VS Code could not be opened."); } });
      settings({ section: "configuration" });
      await user.click(await screen.findByRole("button", { name: "Open folder in VS Code" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("VS Code could not be opened.");
    });

    it("exports, saying so only when a file was written", async () => {
      const user = userEvent.setup();
      let saved = false;
      const calls = backend({ exported: () => saved });
      settings({ section: "configuration" });
      await screen.findByText("/home/me/.config/nimble");
      await user.click(screen.getByRole("button", { name: "Export…" }));
      await waitFor(() => expect(requests(calls, "export")).toHaveLength(1));
      expect(screen.queryByText("Configuration exported")).not.toBeInTheDocument();
      saved = true;
      await user.click(screen.getByRole("button", { name: "Export…" }));
      expect(await screen.findByText("Configuration exported")).toBeInTheDocument();
    });

    it("drops an export's error once a later export works", async () => {
      const user = userEvent.setup();
      let writable = false;
      backend({ exported: () => {
        if (!writable) throw new Error("That folder is read-only.");
        return true;
      } });
      settings({ section: "configuration" });
      await screen.findByText("/home/me/.config/nimble");
      await user.click(screen.getByRole("button", { name: "Export…" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("That folder is read-only.");
      writable = true;
      await user.click(screen.getByRole("button", { name: "Export…" }));
      expect(await screen.findByText("Configuration exported")).toBeInTheDocument();
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });

    it("says why a configuration request failed", async () => {
      const user = userEvent.setup();
      backend({
        revealFolder: () => {
          throw new Error("No file manager");
        },
      });
      settings({ section: "configuration" });
      await screen.findByText("/home/me/.config/nimble");
      await user.click(screen.getByRole("button", { name: "Show in Files" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("No file manager");
    });

    it("says why the folder could not load", async () => {
      backend({
        load: () => {
          throw new Error("Folder is gone");
        },
      });
      settings({ section: "configuration" });
      expect(await screen.findByRole("alert")).toHaveTextContent("Folder is gone");
      expect(screen.getByText("…")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Import…" })).toBeDisabled();
    });

    it("blocks importing and changing the folder while Leader Cuts has unsaved changes", async () => {
      backend();
      settings({ section: "configuration", value: leaders(SAVED, null, true) });
      await screen.findByText("/home/me/.config/nimble");
      expect(screen.getByRole("button", { name: "Change…" })).toBeDisabled();
      expect(screen.getByRole("button", { name: "Import…" })).toBeDisabled();
      expect(screen.getByRole("button", { name: "Export…" })).toBeEnabled();
      expect(screen.getByText("Save or discard your changes before editing or replacing the configuration files.")).toBeInTheDocument();
    });
  });

  describe("Updates", () => {
    it("says Nimble is up to date on Stable, and checks again when asked", async () => {
      const user = userEvent.setup();
      backend();
      const { updates } = settings({ section: "updates" });
      expect(await screen.findByText("Nimble 0.4.0", { selector: "b" })).toBeInTheDocument();
      expect(screen.getByText("Stable", { selector: "p" })).toBeInTheDocument();
      expect(screen.getByText("Up to date")).toBeInTheDocument();
      expect(screen.queryByText(/Up to date\./)).not.toBeInTheDocument();
      expect(screen.getByRole("radio", { name: "Stable" })).toHaveAttribute("aria-checked", "true");
      expect(screen.getByText("Get updates after they've been tried on Edge.")).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Check now" }));
      expect(updates.check).toHaveBeenCalledOnce();
    });

    it("names the version a check found and opens the Updates dialog", async () => {
      const user = userEvent.setup();
      backend();
      const available = { info: { current: "0.4.0", version: "0.5.0", date: null, changes: [] }, fake: false };
      const { updates } = settings({ section: "updates", updates: { available } });
      expect(screen.getByText("Nimble 0.5.0 is available")).toBeInTheDocument();
      expect(screen.queryByText(/is available\./)).not.toBeInTheDocument();
      expect(screen.queryByText("Up to date")).not.toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Install…" }));
      expect(updates.openDialog).toHaveBeenCalledOnce();
    });

    it("waits while a check runs", () => {
      backend();
      settings({ section: "updates", updates: { state: "checking" } });
      expect(screen.getByText("Stable · Checking for updates…")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Checking…" })).toBeDisabled();
    });

    it("says why a check failed", () => {
      backend();
      settings({ section: "updates", updates: { state: "failed", error: "Could not check for updates: offline" } });
      expect(screen.getByText("Stable · Couldn't check for updates.")).toBeInTheDocument();
      expect(screen.getByRole("alert")).toHaveTextContent("Could not check for updates: offline");
    });

    it("switches to Edge, and only when the channel changes", async () => {
      const user = userEvent.setup();
      backend();
      const { updates } = settings({ section: "updates" });
      await user.click(screen.getByRole("radio", { name: "Stable" }));
      expect(updates.setChannel).not.toHaveBeenCalled();
      await user.click(screen.getByRole("radio", { name: "Edge" }));
      expect(updates.setChannel).toHaveBeenCalledWith("edge");
    });

    it("explains Edge and that moving back keeps this version", () => {
      backend();
      settings({ section: "updates", updates: { channel: "edge" } });
      expect(screen.getByText("Edge", { selector: "p" })).toBeInTheDocument();
      expect(screen.getByText("Get new features and fixes sooner. You may run into bugs.")).toBeInTheDocument();
      expect(screen.getByText(/moving back to Stable keeps this version/)).toBeInTheDocument();
    });

    it("holds the channel until an install ends", async () => {
      const user = userEvent.setup();
      let fail: (reason: string) => void = () => {};
      const calls = mockCommands({
        app_info: () => ({ name: "Nimble", version: "0.4.0" }),
        update_channel: () => "stable",
        fake_update: () => null,
        check_update: () => ({ current: "0.4.0", version: "0.5.0", date: null, changes: [] }),
        install_update: () => new Promise<null>((_, reject) => (fail = reject)),
      });
      const Live = () => {
        const updates = useUpdates();
        return (
          <ToastProvider>
            <Settings section="updates" onSection={() => {}} onClose={() => {}} updates={updates} textSize={textSizeValue()} />
            <button type="button" onClick={() => void updates.install()}>Start install</button>
            {updates.installError && <p>{updates.installError}</p>}
          </ToastProvider>
        );
      };
      render(<Live />);
      await screen.findByText("Nimble 0.5.0 is available");
      expect(screen.getByRole("radio", { name: "Edge" })).toBeEnabled();

      await user.click(screen.getByText("Start install"));
      expect(screen.getByText("Stable · Installing…")).toBeInTheDocument();
      const edge = screen.getByRole("radio", { name: "Edge" });
      expect(edge).toBeDisabled();
      expect(edge).toHaveAccessibleDescription("You can change the channel when the update finishes installing.");
      expect(screen.getByRole("radio", { name: "Stable" })).toBeDisabled();
      await user.click(edge);
      fireEvent.keyDown(screen.getByRole("radiogroup", { name: "Update channel" }), { key: "ArrowRight" });
      expect(calls.map((call) => call.cmd)).not.toContain("set_update_channel");

      await act(async () => fail("bad signature"));
      expect(await screen.findByText("bad signature")).toBeInTheDocument();
      expect(screen.getByRole("radio", { name: "Edge" })).toBeEnabled();
    });

    it("says why the channel could not be saved", async () => {
      const user = userEvent.setup();
      backend();
      settings({ section: "updates", updates: { setChannel: vi.fn(async () => Promise.reject("Could not save the update channel: read-only")) } });
      await user.click(screen.getByRole("radio", { name: "Edge" }));
      expect(await screen.findByRole("alert")).toHaveTextContent("Could not save the update channel: read-only");
    });
  });
});

describe("Settings › Appearance", () => {
  function themed(options: { saved?: Theme; fail?: boolean; tiled?: boolean; tileFails?: boolean } = {}) {
    const calls = mockCommands({
      app_info: () => ({ name: "Nimble", version: "0.4.0" }),
      runtime_request: ({ request }) => {
        if (request.kind === "permissions") return { accessibility: "notNeeded", inputMonitoring: "notNeeded" };
        throw new Error(`Unexpected ${request.kind}`);
      },
      theme: () => options.saved ?? "system",
      set_theme: ({ theme }) => {
        if (options.fail) throw new Error("Could not save the theme: disk full");
        return theme;
      },
      manage_nimble: () => options.tiled ?? false,
      set_manage_nimble: ({ enabled }) => {
        if (options.tileFails) throw new Error("Could not save the setting: read-only");
        return enabled;
      },
    });
    return calls;
  }

  it("manages Nimble’s own window when asked", async () => {
    const user = userEvent.setup();
    const calls = themed();
    settings({ section: "appearance", platform: "macos" });
    const tile = await screen.findByRole("switch", { name: "Manage Nimble’s window" });
    await waitFor(() => expect(tile).toBeEnabled());
    expect(tile).toHaveAttribute("aria-checked", "false");
    expect(screen.getByText("Nimble’s window floats above your layout and stays where you put it.")).toBeInTheDocument();
    await user.click(tile);
    expect(tile).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText("Nimble arranges its own window in its Workspace’s layout like any other window.")).toBeInTheDocument();
    expect(calls.some((call) => call.cmd === "set_manage_nimble" && (call.payload as { enabled: boolean }).enabled)).toBe(true);
  });

  it("goes back and says why when managing Nimble’s window cannot be saved", async () => {
    const user = userEvent.setup();
    themed({ tiled: true, tileFails: true });
    settings({ section: "appearance", platform: "windows" });
    const tile = await screen.findByRole("switch", { name: "Manage Nimble’s window" });
    await waitFor(() => expect(tile).toHaveAttribute("aria-checked", "true"));
    await user.click(tile);
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not save the setting: read-only");
    expect(tile).toHaveAttribute("aria-checked", "true");
  });

  it("leaves out managing Nimble’s window where Nimble does not manage windows", async () => {
    themed();
    settings({ section: "appearance", platform: "linux" });
    expect(await screen.findByRole("radiogroup", { name: "Theme" })).toBeInTheDocument();
    expect(screen.queryByRole("switch", { name: "Manage Nimble’s window" })).not.toBeInTheDocument();
  });

  it("lives in its own section", async () => {
    const user = userEvent.setup();
    themed();
    settings();
    await user.click(within(nav()).getByRole("button", { name: "Appearance" }));
    expect(screen.getByRole("heading", { name: "Appearance" })).toBeInTheDocument();
    expect(await screen.findByRole("radiogroup", { name: "Theme" })).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Text size" })).toBeInTheDocument();
  });

  it("switches between Auto, Light and Dark and shows the choice at once", async () => {
    const user = userEvent.setup();
    const calls = themed({ saved: "dark" });
    settings({ section: "appearance" });
    const dark = await screen.findByRole("radio", { name: "Dark" });
    expect(dark).toHaveAttribute("aria-checked", "true");
    expect(screen.getByText("Always dark.")).toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: "Light" }));
    expect(document.documentElement.dataset.theme).toBe("light");
    await waitFor(() => expect(calls.some((call) => call.cmd === "set_theme" && (call.payload as { theme: Theme }).theme === "light")).toBe(true));
    await user.click(screen.getByRole("radio", { name: "Auto" }));
    expect(document.documentElement.dataset.theme).toBeUndefined();
    expect(screen.getByText("Follows your computer's light or dark setting.")).toBeInTheDocument();
    const saves = calls.filter((call) => call.cmd === "set_theme").length;
    await user.click(screen.getByRole("radio", { name: "Auto" }));
    expect(calls.filter((call) => call.cmd === "set_theme")).toHaveLength(saves);
  });

  it("updates the open Appearance panel when the theme changes on disk", async () => {
    themed({ saved: "dark" });
    settings({ section: "appearance" });
    expect(await screen.findByRole("radio", { name: "Dark" })).toBeChecked();
    await act(() => emit(THEME_EVENT, "light"));
    expect(await screen.findByText("Always light.")).toBeVisible();
    expect(screen.getByRole("radio", { name: "Light" })).toBeChecked();
  });

  it("goes back and says why when the theme cannot be saved", async () => {
    const user = userEvent.setup();
    themed({ fail: true });
    settings({ section: "appearance" });
    await user.click(await screen.findByRole("radio", { name: "Dark" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not save the theme: disk full");
    expect(screen.getByRole("radio", { name: "Auto" })).toHaveAttribute("aria-checked", "true");
    expect(document.documentElement.dataset.theme).toBeUndefined();
  });

    it("shows the text size and saves a new one only when the slider is let go", async () => {
      themed();
      const { textSize } = settings({ section: "appearance", platform: "macos" });
      const slider = screen.getByRole("slider", { name: "Text size" });
      expect(slider).toHaveValue("110");
      expect(slider).toHaveAttribute("min", "85");
      expect(slider).toHaveAttribute("max", "130");
      expect(slider).toHaveAttribute("step", "5");
      expect(screen.getByText(/⌘ \+, ⌘ - and ⌘ 0 change it too/)).toBeInTheDocument();
      fireEvent.pointerDown(slider);
      fireEvent.change(slider, { target: { value: "125" } });
      expect(slider).toHaveAttribute("aria-valuetext", "125%");
      expect(textSize.set).not.toHaveBeenCalled();
      fireEvent.pointerUp(slider);
      expect(textSize.set).toHaveBeenCalledWith(125);
    });

    it("saves a size set without the pointer or a key, as VoiceOver does", () => {
      themed();
      const { textSize } = settings({ section: "appearance", platform: "macos" });
      const slider = screen.getByRole("slider", { name: "Text size" });
      fireEvent.change(slider, { target: { value: "115" } });
      expect(textSize.set).toHaveBeenCalledExactlyOnceWith(115);
      fireEvent.blur(slider);
      expect(textSize.set).toHaveBeenCalledOnce();
    });

    it("follows a size changed elsewhere after the slider saved one, without saving the old one again", async () => {
      themed();
      const set = vi.fn(async (): Promise<string | null> => null);
      function Panel() {
        const [scale, setScale] = useState(110);
        const textSize = { scale, set: (next: number) => set().then((problem) => { setScale(next); return problem; }), step: async () => null };
        return <><Settings section="appearance" onSection={() => {}} onClose={() => {}} updates={updatesValue()} textSize={textSize} /><button type="button" onClick={() => setScale(110)}>Reset elsewhere</button></>;
      }
      render(<Panel />);
      const slider = screen.getByRole("slider", { name: "Text size" });
      fireEvent.keyDown(slider);
      fireEvent.change(slider, { target: { value: "120" } });
      fireEvent.keyUp(slider);
      await waitFor(() => expect(set).toHaveBeenCalledOnce());
      await act(async () => {});
      expect(slider).toHaveValue("120");
      fireEvent.click(screen.getByText("Reset elsewhere"));
      expect(slider).toHaveValue("110");
      fireEvent.blur(slider);
      expect(set).toHaveBeenCalledOnce();
    });

    it("clears the reason once a new size saves", async () => {
      themed();
      const set = vi.fn(async (): Promise<string | null> => null).mockResolvedValueOnce("Could not save the text size: disk full");
      settings({ section: "appearance", textSize: { set } });
      const slider = screen.getByRole("slider", { name: "Text size" });
      fireEvent.keyDown(slider);
      fireEvent.change(slider, { target: { value: "90" } });
      fireEvent.keyUp(slider);
      expect(await screen.findByRole("alert")).toHaveTextContent("disk full");
      fireEvent.keyDown(slider);
      fireEvent.change(slider, { target: { value: "95" } });
      fireEvent.keyUp(slider);
      await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
    });

    it("goes back to the saved size and says why when a new one cannot be saved", async () => {
      themed();
      const { textSize } = settings({ section: "appearance", textSize: { set: vi.fn(async () => "Could not save the text size: disk full") } });
      const slider = screen.getByRole("slider", { name: "Text size" });
      fireEvent.keyDown(slider);
      fireEvent.change(slider, { target: { value: "90" } });
      fireEvent.keyUp(slider);
      expect(textSize.set).toHaveBeenCalledWith(90);
      await waitFor(() => expect(slider).toHaveValue("110"));
      expect(screen.getByRole("alert")).toHaveTextContent("Could not save the text size: disk full");
      fireEvent.blur(slider);
      expect(textSize.set).toHaveBeenCalledOnce();
      expect(screen.getByText(/Ctrl\+\+, Ctrl\+- and Ctrl\+0 change it too/)).toBeInTheDocument();
    });

});

describe("Settings › About", () => {
  it("sits last and shows the version, channel and system", async () => {
    const user = userEvent.setup();
    backend();
    settings({ platform: "linux", wayland: true });
    const sections = within(nav()).getAllByRole("button").map((button) => button.textContent);
    expect(sections[sections.length - 1]).toBe("About");
    await user.click(within(nav()).getByRole("button", { name: "About" }));
    expect(screen.getByRole("img", { name: "Nimble" })).toBeInTheDocument();
    expect(screen.getByText(/^Workspaces, Benches and Leader Cuts for Windows, macOS and Linux\./)).toBeInTheDocument();
    expect(await screen.findByText("0.4.0", { selector: ".about-ver" })).toBeInTheDocument();
    expect(screen.getByText("Linux · Wayland")).toBeInTheDocument();
    expect(screen.getByText("Nimble checks for updates when it starts and every six hours.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Updates…" }));
    expect(screen.getByRole("heading", { name: "Updates" })).toBeInTheDocument();
    expect(screen.getByText(/^Nimble checks when it starts and every six hours,/)).toBeInTheDocument();
    expect(within(nav()).getByRole("button", { name: "Updates" })).toHaveFocus();
  });

  it("names macOS, Windows and X11", () => {
    backend();
    settings({ section: "about", platform: "macos" });
    expect(screen.getByText("macOS")).toBeInTheDocument();
    cleanup();
    settings({ section: "about", platform: "windows" });
    expect(screen.getByText("Windows")).toBeInTheDocument();
  });

  it.each<{ platform: Platform; wayland: boolean; waylandSession?: boolean; pill: string; statement: string }>([
    {
      platform: "macos",
      wayland: false,
      pill: "macOS",
      statement: "Benches, Leader Cuts, Workspaces, the Workspace bar and window focus all work on macOS.",
    },
    {
      platform: "windows",
      wayland: false,
      pill: "Windows",
      statement: "Benches, Leader Cuts, Workspaces, the Workspace bar and window focus work on Windows.",
    },
    {
      platform: "linux",
      wayland: false,
      pill: "Linux · X11",
      statement: "Benches, Leader Cuts, Workspaces, the Workspace bar and window focus work on X11.",
    },
    {
      platform: "linux",
      wayland: true,
      pill: "Linux · Wayland",
      statement: "Bench launching and shortcut Leader Cuts work on Wayland, and the Workspace bar runs on Sway, Hyprland, KDE, and GNOME with Nimble's extension. Tap, Hold and Hyper leaders need the keyboard helper in Permissions. Window placement, window focus and Workspaces need Sway, KDE Plasma 6, Hyprland with a Lua config, or GNOME with Nimble's extension.",
    },
    {
      platform: "linux",
      wayland: false,
      waylandSession: true,
      pill: "Linux · Wayland",
      statement: "Benches, Workspaces, the Workspace bar, window focus and shortcut Leader Cuts work on GNOME with Nimble's extension. Tap, Hold and Hyper leaders need the keyboard helper in Permissions. Dragging tiled windows and animating them aren't available.",
    },
  ])("says what works on $pill without claiming parity", ({ platform, wayland, waylandSession, pill, statement }) => {
    backend();
    settings({ section: "about", platform, wayland, waylandSession });
    const row = screen.getByText("Running on").closest(".set-row") as HTMLElement;
    expect(within(row).getByText(pill)).toBeInTheDocument();
    expect(within(row).getByText(statement)).toBeInTheDocument();
    expect(screen.queryByText(/works the same/i)).not.toBeInTheDocument();
  });

  it("says what works where Nimble manages windows on Wayland", () => {
    backend();
    settings({ section: "about", host: SWAY });
    const row = screen.getByText("Running on").closest(".set-row") as HTMLElement;
    expect(within(row).getByText("Linux · Wayland")).toBeInTheDocument();
    expect(within(row).getByText(/Workspaces, the Workspace bar, window focus and shortcut Leader Cuts work on Sway/)).toBeInTheDocument();
    cleanup();
    settings({ section: "about", host: { platform: "linux", wayland: false, waylandSession: true } });
    expect(screen.getByText(/work on GNOME with Nimble's extension/)).toBeInTheDocument();
  });

  it("opens the logs folder and reports when the file manager cannot open it", async () => {
    const user = userEvent.setup();
    const revealLogsFolder = vi.fn<() => null>().mockReturnValueOnce(null).mockImplementationOnce(() => {
      throw new Error("File manager unavailable");
    });
    const calls = backend({ revealLogsFolder });
    settings({ section: "about" });
    const button = screen.getByRole("button", { name: "Open logs folder" });
    await user.click(button);
    await waitFor(() => expect(requests(calls, "revealLogsFolder")).toHaveLength(1));
    await user.click(button);
    expect(await screen.findByText(/Couldn't open the logs folder: .*File manager unavailable/)).toBeInTheDocument();
    expect(requests(calls, "revealLogsFolder")).toHaveLength(2);
  });

  it("shares usage statistics until the switch in Privacy is turned off", async () => {
    const user = userEvent.setup();
    let share = true;
    mockCommands({
      statistics: () => ({ confirmed: false, share, doNotTrack: false, sends: true }),
      statistics_preview: () => "{}",
      set_share_statistics: (args) => {
        share = args.share;
        return null;
      },
    });
    settings({ section: "privacy" });
    const toggle = screen.getByRole("switch", { name: "Share usage statistics" });
    await waitFor(() => expect(toggle).toBeChecked());
    expect(screen.getByText(/Nothing is counted or sent until you choose Continue/)).toBeVisible();
    await user.click(toggle);
    await waitFor(() => expect(toggle).not.toBeChecked());
    expect(share).toBe(false);
  });

  it("names every reason Nimble goes online", () => {
    backend();
    settings({ section: "about" });
    expect(screen.getByText(/check for updates, for the AI accounts and GitHub repositories you add, to send the usage summary you can turn off in Privacy, and when something you set up runs/)).toBeInTheDocument();
    cleanup();
    backend();
    settings({ section: "updates" });
    expect(screen.getByText(/check for updates, for the AI accounts and GitHub repositories you add, to send the usage summary you can turn off in Privacy, and when something you set up runs/)).toBeInTheDocument();
  });

  it("copies a link instead of opening it", async () => {
    const user = userEvent.setup();
    backend();
    const writeText = vi.fn(async () => {});
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    settings({ section: "about", platform: "linux" });
    expect(screen.getByText("Linux · X11")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Copy the source code link" }));
    expect(writeText).toHaveBeenCalledWith("https://github.com/kerwincarpede/nimble");
    expect(await screen.findByText("Link copied")).toBeInTheDocument();
    writeText.mockRejectedValueOnce(new Error("denied"));
    await user.click(screen.getByRole("button", { name: "Copy the documentation link" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't copy the link");
  });

  it("says so when there is no clipboard to copy a link to", async () => {
    const user = userEvent.setup();
    backend();
    Object.defineProperty(navigator, "clipboard", { value: undefined, configurable: true });
    settings({ section: "about" });
    await user.click(screen.getByRole("button", { name: "Copy the releases link" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't copy the link");
  });
});

describe("Settings › Leader menu", () => {
  it("is a section of its own", async () => {
    mockCommands({
      app_info: () => ({ name: "Nimble", version: "0.4.0" }),
      runtime_request: ({ request }) => {
        if (request.kind === "permissions") return { accessibility: "notNeeded", inputMonitoring: "notNeeded" };
        throw new Error(`Unexpected ${request.kind}`);
      },
      leader_request: ({ request }) => {
        if (request.kind === "menuSettings") return { place: "bottom", screen: "main", seeThrough: 30, roundness: 16, motion: "calm" };
        throw new Error(`Unexpected ${request.kind}`);
      },
    });
    settings({ section: "leaderMenu" });
    expect(within(nav()).getByRole("button", { name: "Leader menu" })).toHaveAttribute("aria-current", "true");
    expect(screen.getByRole("heading", { name: "Leader menu" })).toBeInTheDocument();
    expect(await screen.findByRole("radio", { name: "Bottom" })).toHaveAttribute("aria-checked", "true");
  });
});
