import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import { HostContext } from "../../app/platform";
import { ToastProvider } from "../../app/toasts";
import type { PresetSummary, ThemeFocus } from "../../bar/api";
import { resetSettings } from "../../runtime/settingStore";
import { mockCommands } from "../../test/mockCommands";
import FocusRow from "./FocusRow";

it("keeps the name of a new look when it could not be saved", async () => {
  const user = userEvent.setup();
  resetSettings({ highlight: { enabled: true } });
  mockCommands({
    highlight_request: () => ({ backend: "macos", compositor: null, composited: true, autoRadius: 10 }),
    runtime_request: () => { throw new Error("disk is full"); },
  });
  const theme = { id: "ember", name: "Ember" } as PresetSummary;
  const focus = {
    defaults: { mark: "frame", color: "theme", blend: 0, width: 2, opacity: 55, roundness: "auto", placement: "outside", motion: "jump" },
    overrides: { width: 6 }, accent: { dark: "#f4a259", light: "#b0611a" },
  } as ThemeFocus;
  render(<HostContext.Provider value={{ platform: "macos", wayland: false }}><ToastProvider>
    <FocusRow theme={theme} onChange={() => {}} onSwitches={() => {}} focus={focus} />
  </ToastProvider></HostContext.Provider>);
  await user.click(await screen.findByRole("button", { name: "Change window focus" }));
  await user.click(screen.getByRole("button", { name: "Save look…" }));
  await user.type(screen.getByRole("textbox", { name: "Look name" }), "Bold{Enter}");
  expect(await screen.findByText(/disk is full/)).toBeVisible();
  expect(screen.queryByText("Saved Bold")).toBeNull();
  expect(screen.getByRole("textbox", { name: "Look name" })).toHaveValue("Bold");
});
