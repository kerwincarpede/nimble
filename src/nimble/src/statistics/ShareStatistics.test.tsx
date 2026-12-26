import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { emit } from "@tauri-apps/api/event";
import { describe, expect, it } from "vitest";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import { mockCommands } from "../test/mockCommands";
import type { StatisticsStatus } from "./api";
import ShareStatistics from "./ShareStatistics";
import { useStatistics } from "./useStatistics";

function Harness() {
  return <ShareStatistics statistics={useStatistics()} />;
}

function backend(start: Partial<StatisticsStatus> = {}, saveFails = false) {
  const state = { status: { confirmed: true, share: true, doNotTrack: false, sends: true, ...start }, snap: "2-9" };
  const calls = mockCommands({
    statistics: () => state.status,
    statistics_preview: () => JSON.stringify({ schema: 1, used: { snap: state.status.share ? state.snap : "none" } }, null, 2),
    set_share_statistics: ({ share }) => {
      if (saveFails) throw new Error("Could not save your choice: settings.toml is read-only");
      state.status = { ...state.status, share };
      return null;
    },
  });
  return { calls, state };
}

const toggle = () => screen.findByRole("switch", { name: "Share usage statistics" });

describe("ShareStatistics", () => {
  it("turns sharing off and shows a summary without counts", async () => {
    const user = userEvent.setup();
    const { calls } = backend();
    render(<Harness />);
    await waitFor(async () => expect(await toggle()).toBeChecked());
    await user.click(screen.getByText("See the summary"));
    expect(screen.getByRole("region", { name: "Usage summary" })).toHaveTextContent('"snap": "2-9"');
    await user.click(await toggle());
    await waitFor(async () => expect(await toggle()).not.toBeChecked());
    expect(calls.filter(({ cmd }) => cmd === "set_share_statistics").map(({ payload }) => payload)).toEqual([{ share: false }]);
    expect(screen.getByRole("region", { name: "Usage summary" })).toHaveTextContent('"snap": "none"');
    expect(screen.getByText(/Nothing is sent while sharing is off/)).toBeVisible();
  });

  it("keeps the keyboard on the switch while it saves, and saves once", async () => {
    const user = userEvent.setup();
    let answer = () => {};
    const calls = mockCommands({
      statistics: () => ({ confirmed: true, share: true, doNotTrack: false, sends: true }),
      statistics_preview: () => "{}",
      set_share_statistics: () => new Promise<null>((resolve) => { answer = () => resolve(null); }),
    });
    render(<Harness />);
    const share = await toggle();
    await waitFor(() => expect(share).toBeEnabled());
    act(() => share.focus());
    await user.keyboard(" ");
    expect(share).toBeEnabled();
    expect(share).toHaveFocus();
    await user.keyboard(" ");
    await act(async () => answer());
    expect(calls.filter(({ cmd }) => cmd === "set_share_statistics")).toHaveLength(1);
  });

  it("shows off, says why and can’t be changed when DO_NOT_TRACK is set", async () => {
    const user = userEvent.setup();
    const { calls } = backend({ share: false, doNotTrack: true });
    render(<Harness />);
    const reason = await screen.findByRole("note");
    expect(reason).toHaveTextContent("Sharing stays off because DO_NOT_TRACK is set on this computer.");
    const off = await toggle();
    expect(off).not.toBeChecked();
    expect(off).toBeDisabled();
    expect(off).toHaveAccessibleDescription(/DO_NOT_TRACK is set/);
    await user.click(off);
    expect(calls.some(({ cmd }) => cmd === "set_share_statistics")).toBe(false);
  });

  it("keeps the switch as it was and says why when the choice can’t be saved", async () => {
    const user = userEvent.setup();
    backend({}, true);
    render(<Harness />);
    await waitFor(async () => expect(await toggle()).toBeChecked());
    await user.click(await toggle());
    expect(await screen.findByRole("alert")).toHaveTextContent("settings.toml is read-only");
    expect(await toggle()).toBeChecked();
  });

  it("follows a change made in settings.toml", async () => {
    const { state } = backend();
    render(<Harness />);
    await waitFor(async () => expect(await toggle()).toBeChecked());
    state.status = { ...state.status, share: false };
    await act(() => emit(CONFIG_CHANGED_EVENT, { revision: "r2" }));
    await waitFor(async () => expect(await toggle()).not.toBeChecked());
  });

  it("says when this copy never sends a summary", async () => {
    backend({ sends: false });
    render(<Harness />);
    expect(await screen.findByRole("note")).toHaveTextContent("isn’t a published release");
  });

  it("says when the summary can’t be read", async () => {
    const user = userEvent.setup();
    mockCommands({});
    render(<Harness />);
    expect(await screen.findByRole("alert")).toHaveTextContent("Couldn’t read whether statistics are shared.");
    expect(await toggle()).toBeDisabled();
    await user.click(screen.getByText("See the summary"));
    expect(screen.getByText("Couldn’t make the summary.")).toBeVisible();
  });
});
