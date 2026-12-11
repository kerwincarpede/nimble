import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it } from "vitest";
import { mockCommands } from "../test/mockCommands";
import type { GnomeExtensionState } from "./gnomeExtension";
import GnomeExtensionRow from "./GnomeExtensionRow";

afterEach(cleanup);

function backend(start: GnomeExtensionState, after: GnomeExtensionState = { state: "signInNeeded" }) {
  let current = start;
  return Object.assign(mockCommands({
    gnome_extension: () => current,
    gnome_extension_install: () => (current = after),
    gnome_extension_remove: () => (current = { state: "notInstalled" }),
  }), { set: (next: GnomeExtensionState) => (current = next) });
}

describe("GNOME extension row", () => {
  it("shows the extension turned on elsewhere when you come back to Nimble", async () => {
    let current: GnomeExtensionState = { state: "off" };
    mockCommands({ gnome_extension: () => current });
    render(<GnomeExtensionRow />);
    expect(await screen.findByRole("button", { name: "Turn on" })).toBeTruthy();
    current = { state: "ready" };
    fireEvent.focus(window);
    expect(await screen.findByText("On")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Turn on" })).toBeNull();
  });

  it("installs the extension and asks for a new sign-in", async () => {
    const calls = backend({ state: "notInstalled" });
    render(<GnomeExtensionRow />);
    await userEvent.click(await screen.findByRole("button", { name: "Install the GNOME extension" }));
    expect(await screen.findByText(/Sign out and in again to load the extension/)).toBeTruthy();
    expect(calls.some((call) => call.cmd === "gnome_extension_install")).toBe(true);
  });

  it("shows the extension's new state when you come back from GNOME's Extensions app", async () => {
    const calls = backend({ state: "ready" });
    render(<GnomeExtensionRow />);
    expect(await screen.findByText("On")).toBeTruthy();
    calls.set({ state: "off" });
    window.dispatchEvent(new Event("focus"));
    expect(await screen.findByRole("button", { name: "Turn on the GNOME extension" })).toBeTruthy();
    expect(screen.queryByText("On")).toBeNull();
  });

  it("offers an update when this Nimble bundles a newer copy", async () => {
    backend({ state: "updateAvailable", installed: 1, bundled: 2 });
    render(<GnomeExtensionRow />);
    expect(await screen.findByRole("button", { name: "Update the GNOME extension" })).toBeTruthy();
    expect(screen.getByText(/newer GNOME extension/)).toBeTruthy();
  });

  it("says the Workspace bar waits for an update and a new sign-in, until the copy can show it", async () => {
    backend({ state: "updateAvailable", installed: 2, bundled: 3 });
    const old = render(<GnomeExtensionRow />);
    expect(await screen.findByText(/Update it, then sign out and in again to show the Workspace bar\./)).toBeTruthy();
    old.unmount();
    backend({ state: "updateAvailable", installed: 3, bundled: 4 });
    render(<GnomeExtensionRow />);
    expect(await screen.findByText(/Update it, then sign out and in again\.$/)).toBeTruthy();
  });

  it("removes the extension", async () => {
    const calls = backend({ state: "ready" });
    render(<GnomeExtensionRow />);
    expect(await screen.findByText("On")).toBeTruthy();
    expect(screen.getByText("The extension is on. Turning it off in GNOME's Extensions app, or choosing Remove, puts every window back where it was.")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Remove the GNOME extension" }));
    expect(await screen.findByRole("button", { name: "Install the GNOME extension" })).toHaveFocus();
    expect(calls.some((call) => call.cmd === "gnome_extension_remove")).toBe(true);
  });

  it("explains an unsupported GNOME and offers nothing to install", async () => {
    backend({ state: "unsupported", shell: 46, supported: [50, 51] });
    render(<GnomeExtensionRow />);
    expect(await screen.findByText(/supports GNOME 50 and 51\. You have GNOME 46/)).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("asks to turn the extension on when GNOME has it off", async () => {
    backend({ state: "off" }, { state: "ready" });
    render(<GnomeExtensionRow />);
    await userEvent.click(await screen.findByRole("button", { name: "Turn on the GNOME extension" }));
    expect(await screen.findByText("On")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Remove the GNOME extension" })).toHaveFocus();
  });

  it("shows nothing outside GNOME on Wayland", async () => {
    const calls = backend({ state: "notNeeded" });
    const { container } = render(<GnomeExtensionRow />);
    await waitFor(() => expect(calls.some((call) => call.cmd === "gnome_extension")).toBe(true));
    expect(container.textContent).toBe("");
  });

  it("shows why an install failed", async () => {
    mockCommands({
      gnome_extension: () => ({ state: "notInstalled" }),
      gnome_extension_install: () => {
        throw new Error("Could not install Nimble's GNOME extension.");
      },
    });
    render(<GnomeExtensionRow />);
    await userEvent.click(await screen.findByRole("button", { name: "Install the GNOME extension" }));
    expect((await screen.findByRole("alert")).textContent).toMatch(/Could not install/);
  });
});
