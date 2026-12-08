import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { HostContext, type Host } from "../../app/platform";
import { mockCommands } from "../../test/mockCommands";
import type { SystemReading } from "./api";
import { CpuPanel, MemoryPanel } from "./SystemPanel";
import { SystemPanelReading } from "./useSystemReading";

const gb = (amount: number) => Math.round(amount * 1024 ** 3);

function renderPanel(host: Host, reading: SystemReading | null, kind: "cpu" | "memory") {
  return render(
    <HostContext value={host}>
      <SystemPanelReading value={reading}>
        {kind === "cpu" ? <CpuPanel /> : <MemoryPanel />}
      </SystemPanelReading>
    </HostContext>,
  );
}

const windowsReading: SystemReading = {
  revision: 4,
  cpuPercent: 34,
  cpuHistory: [22, 28, 34],
  memory: { usedBytes: gb(14.2), totalBytes: gb(32), usedPercent: 44 },
  memoryHistory: [41, 44],
  detail: {
    coreLoad: [40, 28, 36, 32],
    coreCounts: null,
    memory: null,
    pressure: null,
    swap: { usedBytes: gb(1.5), totalBytes: gb(8) },
    busiestApps: [
      { pid: 100, name: "Code", cpuTenths: 142 },
      { pid: 200, name: "msedge", cpuTenths: 68 },
    ],
    largestApps: [
      { pid: 200, name: "msedge", bytes: gb(3.4) },
      { pid: 100, name: "Code", bytes: gb(2.1) },
    ],
    systemMonitor: "Task Manager",
  },
};

const linuxReading: SystemReading = {
  revision: 4,
  cpuPercent: 27,
  cpuHistory: [19, 25, 27],
  memory: { usedBytes: gb(11.4), totalBytes: gb(24), usedPercent: 48 },
  memoryHistory: [46, 48],
  detail: {
    coreLoad: [30, 24, 29, 25],
    coreCounts: null,
    memory: null,
    pressure: null,
    swap: { usedBytes: gb(0.5), totalBytes: gb(8) },
    busiestApps: [
      { pid: 12, name: "firefox", cpuTenths: 115 },
      { pid: 34, name: "cargo", cpuTenths: 82 },
    ],
    largestApps: [
      { pid: 12, name: "firefox", bytes: gb(2.8) },
      { pid: 34, name: "cargo", bytes: gb(1.2) },
    ],
    systemMonitor: "Mission Center",
  },
};

describe("SystemPanel across platforms", () => {
  it("shows Windows wording, page file, uniform cores and Task Manager without macOS-only rows", async () => {
    const user = userEvent.setup();
    const calls = mockCommands({ open_activity_monitor: () => null });
    const host: Host = { platform: "windows", wayland: false };

    const { unmount } = renderPanel(host, windowsReading, "cpu");
    expect(screen.getByText("4 cores")).toBeInTheDocument();
    expect(screen.queryByText(/performance/i)).not.toBeInTheDocument();
    expect(screen.queryByText(/efficiency/i)).not.toBeInTheDocument();
    expect(screen.getByRole("img", { name: "Core 1: 40%" })).toBeInTheDocument();
    const taskManager = screen.getByRole("button", { name: "Open Task Manager" });
    await user.click(taskManager);
    await waitFor(() => expect(calls).toContainEqual({ cmd: "open_activity_monitor", payload: {} }));
    unmount();

    renderPanel(host, windowsReading, "memory");
    expect(screen.getByText("14.2")).toBeInTheDocument();
    expect(screen.getByText(/^of 32 GB/)).toBeInTheDocument();
    expect(screen.getByText("Page file").nextElementSibling).toHaveTextContent("1.5 of 8 GB");
    expect(screen.queryByText("Swap")).not.toBeInTheDocument();
    expect(screen.queryByText(/Pressure/)).not.toBeInTheDocument();
    expect(screen.queryByText("Wired")).not.toBeInTheDocument();
    expect(screen.queryByText("Compressed")).not.toBeInTheDocument();
    expect(screen.queryByText("Cached files")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Open Task Manager" })).toBeInTheDocument();
  });

  it("omits missing swap and memory track off macOS instead of showing zeroes or dashes", () => {
    const host: Host = { platform: "windows", wayland: false };
    const sparse: SystemReading = {
      ...windowsReading,
      memory: null,
      detail: { ...windowsReading.detail!, swap: null },
    };
    const { container } = renderPanel(host, sparse, "memory");
    expect(screen.queryByText("Page file")).not.toBeInTheDocument();
    expect(screen.queryByText(/Pressure/)).not.toBeInTheDocument();
    expect(container.querySelector(".bar-system-memory-track")).toBeNull();
    expect(container.querySelector(".bar-system-memory-details")).toBeNull();
    expect(screen.getByRole("button", { name: "Open Task Manager" })).toBeInTheDocument();
  });

  it("shows the installed Linux monitor and hides the button when none is installed", async () => {
    const user = userEvent.setup();
    mockCommands({
      open_activity_monitor: () => {
        throw new Error("launch failed");
      },
    });
    const host: Host = { platform: "linux", wayland: true };

    const { unmount } = renderPanel(host, linuxReading, "memory");
    expect(screen.getByText("Swap").nextElementSibling).toHaveTextContent("0.5 of 8 GB");
    expect(screen.queryByText("Page file")).not.toBeInTheDocument();
    expect(screen.queryByText(/Pressure/)).not.toBeInTheDocument();
    expect(screen.queryByText("Wired")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Open Mission Center" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not open Mission Center.");
    unmount();

    const noMonitor: SystemReading = {
      ...linuxReading,
      detail: { ...linuxReading.detail!, systemMonitor: null },
    };
    renderPanel(host, noMonitor, "cpu");
    expect(screen.queryByRole("button", { name: /^Open / })).not.toBeInTheDocument();
  });

  it("keeps macOS empty states and Activity Monitor wording unchanged", () => {
    const host: Host = { platform: "macos", wayland: false };
    const { container } = renderPanel(host, null, "memory");
    expect(screen.getByText("Pressure unavailable")).toBeInTheDocument();
    expect(screen.getByText("Swap").nextElementSibling).toHaveTextContent("—");
    for (const label of ["Apps", "Wired", "Compressed", "Cached files"]) {
      expect(screen.getByText(label)).toBeInTheDocument();
    }
    expect(container.querySelector(".bar-system-memory-track")).not.toBeNull();
    expect(screen.getByRole("button", { name: "Open Activity Monitor" })).toBeInTheDocument();
  });
});
