import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { setLocale } from "../test/locale";
import UpdateDialog from "./UpdateDialog";
import type { AvailableUpdate } from "./updates";
import type { Updates } from "./useUpdates";

const AVAILABLE: AvailableUpdate = {
  info: {
    current: "0.4.0",
    version: "0.6.0",
    date: "2026-11-12T09:00:00Z",
    changes: [
      { version: "0.6.0", items: ["Choose a text size", "See an update's progress"] },
      { version: "0.5.0", items: ["Resize the keymap"] },
      { version: "0.4.5", items: [] },
    ],
  },
  fake: false,
};

function updatesValue(overrides: Partial<Updates> = {}): Updates {
  return {
    version: "0.4.0",
    channel: "stable",
    available: null,
    state: "done",
    error: null,
    installing: null,
    installError: null,
    dialog: true,
    check: vi.fn(async () => {}),
    setChannel: vi.fn(async () => {}),
    install: vi.fn(async () => {}),
    openDialog: vi.fn(),
    closeDialog: vi.fn(),
    ...overrides,
  };
}

function dialog(overrides: Partial<Updates> = {}) {
  const updates = updatesValue(overrides);
  render(<UpdateDialog updates={updates} />);
  return { updates, dialog: screen.getByRole("dialog", { name: "Updates" }) };
}

describe("UpdateDialog", () => {
  it("shows a check under way, and closes", async () => {
    const user = userEvent.setup();
    const { updates, dialog: box } = dialog({ state: "checking" });
    expect(within(box).getByText("Checking for updates…")).toBeInTheDocument();
    expect(within(box).getByText("You have 0.4.0.")).toBeInTheDocument();
    await user.click(within(box).getAllByRole("button", { name: "Close" })[1]);
    expect(updates.closeDialog).toHaveBeenCalledOnce();
  });

  it("says when Nimble is up to date", async () => {
    const user = userEvent.setup();
    const { updates, dialog: box } = dialog();
    expect(within(box).getByText("Nimble is up to date")).toBeInTheDocument();
    expect(within(box).getByText("0.4.0 is the newest version.")).toBeInTheDocument();
    await user.click(within(box).getByRole("button", { name: "OK" }));
    expect(updates.closeDialog).toHaveBeenCalledOnce();
  });

  it("shows what an update brings, newest first, and installs it or waits for Later", async () => {
    const user = userEvent.setup();
    const { updates, dialog: box } = dialog({ available: AVAILABLE });
    expect(within(box).getByText("Nimble 0.6.0 is available")).toBeInTheDocument();
    expect(within(box).getByText(/^You have 0\.4\.0\. Released /)).toBeInTheDocument();
    const newest = within(box).getByRole("region", { name: "Changes in 0.6.0" });
    expect(newest).toHaveTextContent("What's new");
    expect(within(newest).getAllByRole("listitem").map((item) => item.textContent)).toEqual(["Choose a text size", "See an update's progress"]);
    expect(within(box).getByRole("region", { name: "Changes in 0.5.0" })).toHaveTextContent("Also included");
    expect(within(box).queryByRole("region", { name: "Changes in 0.4.5" })).not.toBeInTheDocument();
    expect(within(box).getByText("Nimble restarts to finish. Your Workspaces, Benches and Leader Cuts stay as they are.")).toBeInTheDocument();
    await user.click(within(box).getByRole("button", { name: "Later" }));
    expect(updates.closeDialog).toHaveBeenCalledOnce();
    await user.click(within(box).getByRole("button", { name: "Install and restart" }));
    expect(updates.install).toHaveBeenCalledOnce();
  });

  it("keeps showing a found update while a later check runs or fails", () => {
    const { dialog: box } = dialog({ available: AVAILABLE, state: "checking" });
    expect(within(box).getByText("Nimble 0.6.0 is available")).toBeInTheDocument();
    expect(within(box).getByRole("button", { name: "Install and restart" })).toBeInTheDocument();
    cleanup();
    const { dialog: failed } = dialog({ available: AVAILABLE, state: "failed", error: "Could not check for updates: offline" });
    expect(within(failed).getByText("Nimble 0.6.0 is available")).toBeInTheDocument();
    expect(within(failed).getByRole("button", { name: "Install and restart" })).toBeInTheDocument();
  });

  it("says an update without a changelog brings fixes", () => {
    const { dialog: box } = dialog({ available: { info: { ...AVAILABLE.info, date: null, changes: [] }, fake: false } });
    expect(within(box).getByText("You have 0.4.0.")).toBeInTheDocument();
    expect(within(box).getByText("This update brings fixes and small improvements.")).toBeInTheDocument();
  });

  it("shows the download's progress while installing", () => {
    const { dialog: box } = dialog({ available: AVAILABLE, installing: { downloaded: 14_200_000, total: 28_400_000 } });
    expect(within(box).getByText("Installing Nimble 0.6.0")).toBeInTheDocument();
    expect(within(box).getByRole("progressbar", { name: "Download" })).toHaveAttribute("aria-valuenow", "50");
    expect(within(box).getByText("14.2 of 28.4 MB")).toBeInTheDocument();
    expect(within(box).getByText("50%")).toBeInTheDocument();
    expect(within(box).queryByRole("button", { name: "Install and restart" })).not.toBeInTheDocument();
  });

  it("names the release month in English whatever the system's language", () => {
    setLocale("de-DE");
    const date = new Date(2026, 10, 12, 12).toISOString();
    const { dialog: box } = dialog({ available: { ...AVAILABLE, info: { ...AVAILABLE.info, date } } });
    expect(within(box).getByText("You have 0.4.0. Released 12 November.")).toBeInTheDocument();
  });

  it("writes the download's progress with the system's decimal mark", () => {
    setLocale("de-DE");
    const { dialog: box } = dialog({ available: AVAILABLE, installing: { downloaded: 14_200_000, total: 28_400_000 } });
    expect(within(box).getByText("14,2 of 28,4 MB")).toBeInTheDocument();
  });

  it("shows a download of unknown size without a percentage", () => {
    const { dialog: box } = dialog({ available: AVAILABLE, installing: { downloaded: 1_000_000, total: null } });
    expect(within(box).getByRole("progressbar", { name: "Download" })).not.toHaveAttribute("aria-valuenow");
    expect(within(box).getByText("1.0 MB")).toBeInTheDocument();
  });

  it("poses the mark for each state, filling its slot as the download goes", () => {
    const pose = (overrides: Partial<Updates>) => {
      const { unmount } = render(<UpdateDialog updates={updatesValue(overrides)} />);
      const mark = screen.getByRole("dialog", { name: "Updates" }).querySelector("svg.mark");
      const result = { pose: mark?.getAttribute("class"), fill: (mark?.querySelector(".mark-fill") as SVGElement | null)?.style.getPropertyValue("--fill") ?? null };
      unmount();
      return result;
    };
    expect(pose({ state: "checking" }).pose).toContain("pose-peek");
    expect(pose({}).pose).toContain("pose-home");
    expect(pose({ available: AVAILABLE }).pose).toContain("pose-float");
    expect(pose({ available: AVAILABLE, installing: { downloaded: 7_100_000, total: 28_400_000 } })).toEqual({ pose: "mark pose-swap", fill: "0.25" });
    expect(pose({ available: AVAILABLE, installing: { downloaded: 1_000_000, total: null } })).toEqual({ pose: "mark pose-swap", fill: null });
    expect(pose({ available: AVAILABLE, installError: "bad signature" }).pose).toBeUndefined();
  });

  it("says why an install failed and tries again", async () => {
    const user = userEvent.setup();
    const { updates, dialog: box } = dialog({ available: AVAILABLE, installError: "The update could not be installed: bad signature" });
    expect(within(box).getByText("Couldn't update Nimble")).toBeInTheDocument();
    expect(within(box).getByText("Nimble 0.6.0 did not install. You still have 0.4.0.")).toBeInTheDocument();
    expect(within(box).getByRole("alert")).toHaveTextContent("bad signature");
    await user.click(within(box).getByRole("button", { name: "Try again" }));
    expect(updates.install).toHaveBeenCalledOnce();
  });

  it("keeps focus in the dialog when Try again gives way to the next step", async () => {
    const user = userEvent.setup();
    const failed = updatesValue({ state: "failed", error: "Could not check for updates: offline" });
    const { rerender } = render(<UpdateDialog updates={failed} />);
    const box = screen.getByRole("dialog", { name: "Updates" });
    await user.click(within(box).getByRole("button", { name: "Try again" }));
    rerender(<UpdateDialog updates={{ ...failed, state: "checking", error: null }} />);
    expect(box).toContainElement(document.activeElement as HTMLElement);

    const broken = updatesValue({ available: AVAILABLE, installError: "bad signature" });
    rerender(<UpdateDialog updates={broken} />);
    await user.click(within(box).getByRole("button", { name: "Try again" }));
    rerender(<UpdateDialog updates={{ ...broken, installError: null, installing: { downloaded: 0, total: null } }} />);
    expect(box).toContainElement(document.activeElement as HTMLElement);
  });

  it("says why a check failed and checks again", async () => {
    const user = userEvent.setup();
    const { updates, dialog: box } = dialog({ state: "failed", error: "Could not check for updates: offline" });
    expect(within(box).getByText("Couldn't check for updates")).toBeInTheDocument();
    expect(within(box).getByRole("alert")).toHaveTextContent("offline");
    await user.click(within(box).getByRole("button", { name: "Try again" }));
    expect(updates.check).toHaveBeenCalledOnce();
  });
});
