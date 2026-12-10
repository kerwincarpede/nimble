import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { ToastProvider } from "../app/toasts";
import { mockCommands } from "../test/mockCommands";
import ConflictNotice from "./ConflictNotice";
import type { ManagementStatus } from "./api";

const status: ManagementStatus = { ownership: "disabled", enabled: false, permission: true, displays: [], workspaceMode: "focus" };

function open(conflict: string | null) {
  mockCommands({ live_workspace_request: () => ({ ...status, conflict }) });
  const show = vi.fn();
  render(<ToastProvider><ConflictNotice show={show} /></ToastProvider>);
  return show;
}

describe("the window manager notice", () => {
  it("says window management is off when another window manager ran at startup", async () => {
    const user = userEvent.setup();
    const show = open("yabai");
    expect(await screen.findByText("Window management is off because yabai is running.")).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Show" }));
    expect(show).toHaveBeenCalledOnce();
  });

  it("stays quiet when no other window manager is running", async () => {
    open(null);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(screen.queryByText(/Window management is off/)).toBeNull();
  });
});
