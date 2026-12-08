import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it } from "vitest";
import { ToastProvider } from "../../app/toasts";
import type { BarSettingsStatus, LayoutNoticeSettings } from "../../bar/api";
import { mockCommands } from "../../test/mockCommands";
import { BarControls } from "./BarFocusPanes";

it("shows layout changes as a 1.2 second drop by default and saves each choice", async () => {
  const user = userEvent.setup();
  let layoutNotice: LayoutNoticeSettings | undefined;
  mockCommands({
    bar_settings: (request): BarSettingsStatus => {
      layoutNotice = request.layoutNotice ?? layoutNotice;
      return { enabled: true, menuBarAutoHide: true, displays: [], layoutNotice };
    },
  });
  const open = () => render(<ToastProvider><BarControls barOn onChanged={() => {}} place="every display" /></ToastProvider>);
  const first = open();
  expect(await screen.findByRole("switch", { name: "Show layout changes" })).toBeChecked();
  expect(screen.getByRole("radio", { name: "Drop" })).toBeChecked();
  expect(screen.getByRole("radio", { name: "1.2 s" })).toBeChecked();

  await user.click(screen.getByRole("radio", { name: "All three" }));
  await user.click(await screen.findByRole("radio", { name: "1.8 s" }));
  first.unmount();
  open();
  expect(await screen.findByRole("radio", { name: "All three" })).toBeChecked();
  expect(screen.getByRole("radio", { name: "1.8 s" })).toBeChecked();

  await user.click(screen.getByRole("switch", { name: "Show layout changes" }));
  expect(layoutNotice).toEqual({ enabled: false, style: "all", stayMs: 1800 });
  expect(screen.queryByRole("radio", { name: "All three" })).toBeNull();
});
