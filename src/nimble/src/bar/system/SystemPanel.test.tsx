import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { HostContext, type Host } from "../../app/platform";
import { setLocale } from "../../test/locale";
import { mockCommands } from "../../test/mockCommands";
import type { SystemReading } from "./api";
import { CpuPanel, MemoryPanel } from "./SystemPanel";
import { SystemPanelReading } from "../readings";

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
  it("writes memory and busy apps with the system's decimal mark", () => {
    setLocale("de-DE");
    const host: Host = { platform: "windows", wayland: false };
    const { unmount } = renderPanel(host, windowsReading, "memory");
    expect(screen.getByText("14,2")).toBeInTheDocument();
    expect(screen.getByText("1,5 of 8 GB")).toBeInTheDocument();
    unmount();
    renderPanel(host, windowsReading, "cpu");
    expect(screen.getByText("14,2%")).toBeInTheDocument();
  });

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
    expect(await screen.findByRole("alert")).toHaveTextContent("Couldn't open Mission Center.");
    unmount();

    const noMonitor: SystemReading = {
      ...linuxReading,
      detail: { ...linuxReading.detail!, systemMonitor: null },
    };
    renderPanel(host, noMonitor, "cpu");
    expect(screen.queryByRole("button", { name: /^Open / })).not.toBeInTheDocument();
  });

  const macReading: SystemReading = {
    revision: 5,
    cpuPercent: 23,
    cpuHistory: [22, 23],
    memory: { usedBytes: gb(14.2), totalBytes: gb(24), usedPercent: 59 },
    memoryHistory: [58, 59],
    detail: {
      coreLoad: [38, 31, 12, 9],
      coreCounts: [{ kind: "performance", count: 2 }, { kind: "efficiency", count: 2 }],
      memory: { appsBytes: gb(9.1), wiredBytes: gb(2.9), compressedBytes: gb(2.2), cachedBytes: gb(6.4) },
      pressure: "normal",
      swap: { usedBytes: gb(0.9), totalBytes: gb(2) },
      busiestApps: windowsReading.detail!.busiestApps,
      largestApps: windowsReading.detail!.largestApps,
    },
  };
  const mac: Host = { platform: "macos", wayland: false };

  it("groups Super and Performance cores apart and leaves out a kind the Mac does not have", () => {
    renderPanel(mac, { ...macReading, detail: { ...macReading.detail!, coreLoad: [80, 5, 6, 7], coreCounts: [{ kind: "super", count: 1 }, { kind: "performance", count: 3 }] } }, "cpu");
    expect(screen.getByText(/1 super · 3 performance$/)).toBeInTheDocument();
    expect(screen.getByText("Super").parentElement).toContainElement(screen.getByRole("img", { name: "Core 1: 80%" }));
    expect(screen.getByText("Performance").parentElement).toContainElement(screen.getByRole("img", { name: "Core 2: 5%" }));
    expect(screen.queryByText(/efficiency/i)).not.toBeInTheDocument();
  });

  it("calls macOS readings unavailable only once the detail is in without them", () => {
    const { unmount, container } = renderPanel(mac, { ...macReading, detail: null }, "memory");
    expect(screen.queryByText(/unavailable/)).not.toBeInTheDocument();
    expect(screen.queryByText("—")).not.toBeInTheDocument();
    for (const label of ["Apps", "Wired", "Compressed", "Cached files"]) {
      expect(screen.getByText(label)).toBeInTheDocument();
    }
    expect(container.querySelector(".bar-system-memory-track")).not.toBeNull();
    expect(screen.getByRole("button", { name: "Open Activity Monitor" })).toBeInTheDocument();
    unmount();

    const { unmount: closeEmpty } = renderPanel(mac, null, "memory");
    expect(screen.queryByText(/unavailable/)).not.toBeInTheDocument();
    closeEmpty();

    renderPanel(mac, { ...macReading, detail: { ...macReading.detail!, pressure: null, swap: null } }, "memory");
    expect(screen.getByText("Pressure unavailable")).toBeInTheDocument();
    expect(screen.getByText("Swap").nextElementSibling).toHaveTextContent("—");
  });

  it.each([
    ["cpu", "Measuring app CPU use…"],
    ["memory", "Measuring app memory…"],
  ] as const)("keeps room in the %s panel for the apps it showed last while it measures them", (kind, measuring) => {
    const rows = (container: HTMLElement) => container.querySelectorAll(".bar-app-list > li").length;
    const first = renderPanel(mac, macReading, kind);
    expect(rows(first.container)).toBe(2);
    first.unmount();

    const { container } = renderPanel(mac, { ...macReading, detail: null }, kind);
    expect(screen.getByText(measuring)).toBeInTheDocument();
    expect(rows(container)).toBe(2);
    expect(screen.queryByRole("list")).not.toBeInTheDocument();
  });

  it.each(["macos", "linux", "windows"] as const)("keeps room for the load by core on %s until it arrives", (platform) => {
    const { container } = renderPanel({ platform, wayland: false }, { ...macReading, detail: null }, "cpu");
    expect(screen.queryByRole("group", { name: "Load by core" })).not.toBeInTheDocument();
    expect(container.querySelectorAll(".bar-system-core")).toHaveLength(1);
    expect(container.querySelector(".bar-system-core-label") !== null).toBe(platform === "macos");
  });
});
