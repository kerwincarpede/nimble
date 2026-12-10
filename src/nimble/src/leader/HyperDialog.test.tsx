import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { OpenSettingsContext } from "../app/openSettings";
import { HostContext, type Host } from "../app/platform";
import { ToastProvider } from "../app/toasts";
import { choose } from "../test/choose";
import { mockCommands } from "../test/mockCommands";
import HyperDialog from "./HyperDialog";
import { newLeader, type HyperConfig, type HyperStatus, type Leader } from "./types";

const off: HyperStatus = {
  supported: true,
  enabled: false,
  key: "capsLock",
  quickPress: "none",
  includeShift: true,
  secureInput: false,
  active: false,
  error: null,
};

function open(
  setHyper: (config: HyperConfig) => HyperStatus,
  { initial = off, nativeInput = true, platform = "macos", leaders = [] }: {
    initial?: HyperStatus; nativeInput?: boolean; platform?: Host["platform"]; leaders?: Leader[];
  } = {},
) {
  const requests: HyperConfig[] = [];
  mockCommands({
    leader_request: ({ request }) => {
      if (request.kind === "setHyper") {
        const { kind: _kind, ...config } = request;
        void _kind;
        requests.push(config);
        return setHyper(config);
      }
      return null;
    },
  });
  const onClose = vi.fn();
  render(
    <HostContext.Provider value={{ platform, wayland: false }}>
      <OpenSettingsContext.Provider value={vi.fn()}>
        <ToastProvider>
          <HyperDialog hyper={initial} nativeInput={nativeInput} leaders={leaders} onClose={onClose} />
        </ToastProvider>
      </OpenSettingsContext.Provider>
    </HostContext.Provider>,
  );
  return { requests, onClose };
}

const hyperKey = () => screen.getByRole("combobox", { name: "Hyper Key" });

describe("HyperDialog", () => {
  it("changes nothing when cancelled after selecting a Hyper key", async () => {
    const user = userEvent.setup();
    const { requests, onClose } = open(() => off);
    const keySelect = screen.getByRole("combobox", { name: "Hyper Key" });
    expect(keySelect).toHaveTextContent("Disabled");
    await choose(user, keySelect, "Caps Lock (⇪)");
    expect(keySelect).toHaveTextContent("Caps Lock (⇪)");
    expect(screen.getByRole("combobox", { name: "Quick Press" })).toHaveTextContent("Does Nothing");
    expect(screen.getByRole("switch", { name: "Include Shift (⇧)" })).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("switch", { name: "Secure Input Compatibility" })).toHaveAttribute("aria-checked", "false");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onClose).toHaveBeenCalled();
    expect(requests).toEqual([]);
  });

  it("applies key, Quick Press, Include Shift and Secure Input Compatibility on Done and closes", async () => {
    const user = userEvent.setup();
    const { requests, onClose } = open((config) => ({ ...off, ...config, active: config.enabled }));
    await choose(user, hyperKey(), "Caps Lock (⇪)");
    expect(screen.getByText(/use Hyper \(⌃⌥⇧⌘\)/)).toBeInTheDocument();

    await choose(user, screen.getByRole("combobox", { name: "Quick Press" }), "Escape (⎋)");
    await user.click(screen.getByRole("switch", { name: "Include Shift (⇧)" }));
    expect(screen.getByText(/use Hyper \(⌃⌥⌘\)/)).toBeInTheDocument();

    await user.click(screen.getByRole("switch", { name: "Secure Input Compatibility" }));
    await choose(user, hyperKey(), "Right Option (⌥)");
    expect(screen.getByText(/when Right Option \(⌥\) is pressed without any other keys/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Done" }));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(requests).toEqual([
      {
        enabled: true,
        key: "rightOption",
        quickPress: "escape",
        includeShift: false,
        secureInput: true,
      },
    ]);
  });

  it("keeps configuration separate from assignments and warns about any competing app", () => {
    open(() => off, { initial: { ...off, enabled: true, active: true } });
    expect(screen.queryByRole("button", { name: "Assign shortcuts" })).not.toBeInTheDocument();
    expect(screen.queryByText(/give each key an action|Your shortcuts appear/)).not.toBeInTheDocument();
    expect(screen.queryByText(/Raycast/)).not.toBeInTheDocument();
    expect(screen.getByText("Only one app should control the Hyper key. Turn off Hyper key control in any other app before enabling it here.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Done" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
  });

  it("can disable an active Hyper key", async () => {
    const user = userEvent.setup();
    const active: HyperStatus = { ...off, enabled: true, active: true };
    const { requests, onClose } = open((config) => ({ ...off, ...config, active: config.enabled }), { initial: active });
    expect(hyperKey()).toHaveTextContent("Caps Lock (⇪)");
    await choose(user, hyperKey(), "Disabled");
    expect(screen.queryByRole("combobox", { name: "Quick Press" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Done" }));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(requests).toEqual([
      {
        enabled: false,
        key: "capsLock",
        quickPress: "none",
        includeShift: true,
        secureInput: false,
      },
    ]);
  });

  it("does not call the backend on Done when nothing changed", async () => {
    const user = userEvent.setup();
    const { requests, onClose } = open(() => off);
    await user.click(screen.getByRole("button", { name: "Done" }));
    expect(onClose).toHaveBeenCalled();
    expect(requests).toEqual([]);
  });

  it("shows what setHyper returns at once, and stays open on a refused remap", async () => {
    const user = userEvent.setup();
    const refused: HyperStatus = { ...off, enabled: true, error: "macOS did not apply the Hyper key remap." };
    const { onClose } = open(() => refused);
    await choose(user, hyperKey(), "Caps Lock (⇪)");
    await user.click(screen.getByRole("button", { name: "Done" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("macOS did not apply the Hyper key remap.");
    expect(hyperKey()).toHaveTextContent("Caps Lock (⇪)");
    expect(onClose).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Done" }));
    expect(onClose).toHaveBeenCalled();
  });

  it("keeps the choice with a permission note when capture is missing", async () => {
    const user = userEvent.setup();
    const { onClose } = open((config) => ({ ...off, ...config, active: false }), { nativeInput: false });
    await choose(user, hyperKey(), "Caps Lock (⇪)");
    expect(screen.getByRole("button", { name: "Allow Accessibility and Input Monitoring" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Done" }));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
  });

  it("shows Windows key names and Office shortcuts only while Shift is included", async () => {
    const user = userEvent.setup();
    open(() => off, { platform: "windows" });
    await user.click(hyperKey());
    expect(screen.getByRole("option", { name: "Right Win" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Left Ctrl" })).toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: "Right Win" }));
    expect(hyperKey()).toHaveTextContent("Right Win");
    expect(screen.getByText(/Ctrl\+Alt\+Shift\+Win/)).toBeInTheDocument();
    expect(screen.getByText(/Office, including W, T, O, P, D, L, X, Y and N/)).toBeInTheDocument();
    expect(screen.queryByRole("switch", { name: "Secure Input Compatibility" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("switch", { name: "Include Shift" }));
    expect(screen.queryByText(/Office, including/)).not.toBeInTheDocument();
    expect(screen.getByText(/Ctrl\+Alt\+Win/)).toBeInTheDocument();
  });

  it("prevents choosing an existing Tap leader as the Hyper key on X11", async () => {
    const user = userEvent.setup();
    const leader = newLeader("Apps", { key: "AltRight", mode: "tap" });
    open(() => off, { platform: "linux", leaders: [leader] });
    await user.click(hyperKey());
    expect(screen.getByRole("option", { name: "Right Super" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Right Alt" })).toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: "Right Alt" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Apps uses a key Hyper needs.");
    expect(screen.getByRole("button", { name: "Done" })).toBeDisabled();
    await choose(user, hyperKey(), "Caps Lock");
    expect(screen.getByRole("button", { name: "Done" })).toBeEnabled();
    expect(screen.queryByRole("switch", { name: "Secure Input Compatibility" })).not.toBeInTheDocument();
  });

  it("reports a failed apply and stays open", async () => {
    const user = userEvent.setup();
    const { onClose } = open(() => {
      throw new Error("Could not save");
    });
    await choose(user, hyperKey(), "Caps Lock (⇪)");
    await user.click(screen.getByRole("button", { name: "Done" }));
    expect(await screen.findByText(/Could not save/)).toBeInTheDocument();
    expect(onClose).not.toHaveBeenCalled();
  });
});
