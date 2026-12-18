import { emit } from "@tauri-apps/api/event";
import { mockWindows } from "@tauri-apps/api/mocks";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { applyCss } from "../../test/css";
import { mockCommands, type CommandHandlers } from "../../test/mockCommands";
import { networkReadingEvent, type NetworkConnection, type NetworkReading } from "./api";
import { NetworkPanel } from "./NetworkPanel";
import { NetworkReadings, NetworkWidget } from "./NetworkWidget";
import { speedParts } from "./words";

const wifi: NetworkConnection = { kind: "wifi", name: "Home", strength: 3, address: "192.168.1.20", nameAccess: null };

const wired: NetworkConnection = { kind: "wired", name: null, strength: null, address: "10.0.0.4", nameAccess: null };

const offline: NetworkConnection = { kind: "offline", name: null, strength: null, address: null, nameAccess: null };

function reading(connection: NetworkConnection | null, change: Partial<NetworkReading> = {}): NetworkReading {
  return { revision: 1, connection, wifiOn: null, speed: null, ...change };
}

function showWidget(connection: NetworkConnection | null, glyph = false, onOpen = () => {}) {
  return render(
    <NetworkReadings value={reading(connection)}><NetworkWidget glyph={glyph} expanded={false} onOpen={onOpen} /></NetworkReadings>,
  );
}

function showPanel(value: NetworkReading, commands: CommandHandlers = {}) {
  const calls = mockCommands(commands);
  render(<NetworkReadings value={value}><NetworkPanel /></NetworkReadings>);
  return calls;
}

const fact = (name: string) => screen.queryByText(name, { selector: "dt" })?.nextElementSibling?.textContent;

beforeEach(() => mockWindows("bar-local"));
afterEach(() => vi.useRealTimers());

describe("Network widget", () => {
  it.each([
    ["Wi-Fi", wifi, "Network: Wi-Fi, Home, good signal"],
    ["Wi-Fi whose name is withheld", { ...wifi, name: null, strength: null }, "Network: Wi-Fi"],
    ["a wired connection", wired, "Network: Wired"],
    ["another kind of connection", { ...wired, kind: "other" }, "Network: Connected"],
    ["no connection", offline, "Network: Offline"],
  ] as const)("names %s in every theme", (_, connection, name) => {
    for (const glyph of [false, true]) {
      const { unmount } = showWidget(connection, glyph);
      expect(screen.getByRole("button", { name })).toHaveAttribute("title", name);
      unmount();
    }
  });

  it.each([[1, 0], [2, 1], [3, 2], [4, 3], [null, 3]])("draws a signal of %s with %s lit waves", (strength, waves) => {
    const { container } = showWidget({ ...wifi, strength });
    expect(container.querySelectorAll(".bar-network-arc")).toHaveLength(3);
    expect(container.querySelectorAll(".bar-network-arc[data-on]")).toHaveLength(waves);
    expect(container.querySelector(".bar-network-slash")).toBeNull();
  });

  it("crosses the signal out and dims it when offline", () => {
    const { container } = showWidget(offline, true);
    expect(container.querySelectorAll(".bar-network-arc[data-on]")).toHaveLength(0);
    expect(container.querySelector(".bar-network-slash")).not.toBeNull();
    expect(container.querySelector("svg")).toHaveAttribute("data-tone", "muted");
  });

  it("keeps its icon readable on a rail, where other readings shrink theirs", () => {
    const removeCss = applyCss("src/bar/network/network.css", "src/bar/device/device.css");
    try {
      const { container } = render(
        <div className="bar-rail">
          <NetworkReadings value={reading(wifi)}><NetworkWidget expanded={false} onOpen={() => {}} /></NetworkReadings>
        </div>,
      );
      expect(getComputedStyle(container.querySelector("svg")!).width).toBe("16px");
    } finally {
      removeCss();
    }
  });

  it("opens the panel", async () => {
    const onOpen = vi.fn();
    showWidget(wifi, false, onOpen);
    await userEvent.setup().click(screen.getByRole("button", { name: /^Network/ }));
    expect(onOpen).toHaveBeenCalledWith(screen.getByRole("button", { name: /^Network/ }));
  });

  it("stays out of the bar until the system answers, then follows each change", async () => {
    mockCommands({ network_reading: () => reading(null) });
    render(<NetworkReadings><NetworkWidget expanded={false} onOpen={() => {}} /></NetworkReadings>);
    await act(async () => {});
    expect(screen.queryByRole("button")).toBeNull();
    await act(() => emit(networkReadingEvent("bar-local"), reading(wifi, { revision: 3 })));
    expect(screen.getByRole("button", { name: "Network: Wi-Fi, Home, good signal" })).toBeInTheDocument();
    await act(() => emit(networkReadingEvent("bar-local"), reading(offline, { revision: 2 })));
    expect(screen.getByRole("button", { name: "Network: Wi-Fi, Home, good signal" })).toBeInTheDocument();
    await act(() => emit(networkReadingEvent("bar-local"), reading(offline, { revision: 4 })));
    expect(screen.getByRole("button", { name: "Network: Offline" })).toBeInTheDocument();
  });
});

it("reads again when its bar returns, having missed a change while hidden", async () => {
  mockWindows("bar-local");
  let now = reading(wifi);
  const calls = mockCommands({ network_reading: () => now });
  render(<NetworkReadings><NetworkWidget expanded={false} onOpen={() => {}} /></NetworkReadings>);
  await screen.findByRole("button", { name: /Home/ });
  now = reading(offline, { revision: 2 });
  await act(() => emit("bar://network-reading/bar-local/again"));
  expect(await screen.findByRole("button", { name: "Network: Offline" })).toBeInTheDocument();
  expect(calls).toHaveLength(2);
});

describe("Network panel", () => {
  it("shows the connection, IP address and live speeds", () => {
    const panel = (value: NetworkReading) => <NetworkReadings value={value}><NetworkPanel /></NetworkReadings>;
    const { rerender } = render(panel(reading(wifi)));
    rerender(panel(reading(wifi, { speed: { download: 12_400_000, upload: 830_000 } })));
    expect(screen.getByText("Home")).toBeInTheDocument();
    expect(fact("Connection")).toBe("Wi-Fi");
    expect(fact("Signal")).toBe("Good");
    expect(fact("IP address")).toBe("192.168.1.20");
    expect(fact("Download")).toBe("12.4 MB/s");
    expect(fact("Upload")).toBe("830 KB/s");
  });

  it("waits for a new speed instead of showing the last one from before it closed", () => {
    const last = reading(wifi, { speed: { download: 12_400_000, upload: 830_000 } });
    const panel = (value: NetworkReading) => <NetworkReadings value={value}><NetworkPanel /></NetworkReadings>;
    const { rerender } = render(panel(last));
    expect(fact("Download")).toBe("—");
    rerender(panel({ ...last, revision: 2, speed: { download: 5_000, upload: 0 } }));
    expect(fact("Download")).toBe("5.0 KB/s");
  });

  it("leaves out what the system does not say", () => {
    vi.useFakeTimers();
    showPanel(reading({ ...wired, address: null }));
    expect(screen.getByText("Wired")).toBeInTheDocument();
    for (const name of ["Connection", "Signal", "IP address"]) expect(fact(name)).toBeUndefined();
    expect(fact("Download")).toBe("—");
    act(() => vi.advanceTimersByTime(4000));
    expect(fact("Download")).toBeUndefined();
  });

  it("says there is no connection, without speeds", () => {
    showPanel(reading(offline));
    expect(screen.getByText("No connection")).toBeInTheDocument();
    expect(screen.queryByRole("term")).toBeNull();
    expect(screen.getByRole("button", { name: "Open network settings" })).toBeInTheDocument();
  });

  it("says so when the connection cannot be read", () => {
    showPanel(reading(null));
    expect(screen.getByText("Network unavailable")).toBeInTheDocument();
  });

  it("opens the system's network settings and reports a failure", async () => {
    const user = userEvent.setup();
    let fails = true;
    const calls = showPanel(reading(wifi), {
      open_network_settings: () => {
        if (fails) throw "No network settings app was found.";
        return null;
      },
    });
    await user.click(screen.getByRole("button", { name: "Open network settings" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No network settings app was found.");
    fails = false;
    await user.click(screen.getByRole("button", { name: "Open network settings" }));
    expect(screen.queryByRole("alert")).toBeNull();
    expect(calls.filter(({ cmd }) => cmd === "open_network_settings")).toHaveLength(2);
  });

  it("turns Wi-Fi off and on from the panel", async () => {
    const user = userEvent.setup();
    const calls = mockCommands({ set_wifi_on: () => null });
    const { rerender } = render(<NetworkReadings value={reading(wifi, { wifiOn: true })}><NetworkPanel /></NetworkReadings>);
    const power = screen.getByRole("switch", { name: "Wi-Fi" });
    expect(power).toBeChecked();
    await user.click(power);
    expect(calls).toEqual([{ cmd: "set_wifi_on", payload: { on: false } }]);
    expect(power).not.toBeChecked();
    rerender(<NetworkReadings value={reading(offline, { revision: 2, wifiOn: false })}><NetworkPanel /></NetworkReadings>);
    expect(power).not.toHaveAttribute("aria-busy");
    await user.click(power);
    expect(calls[calls.length - 1]).toEqual({ cmd: "set_wifi_on", payload: { on: true } });
  });

  it("says why Wi-Fi did not turn off", async () => {
    showPanel(reading(wifi, { wifiOn: true }), { set_wifi_on: () => { throw "Could not turn Wi-Fi off. Try network settings."; } });
    const power = screen.getByRole("switch", { name: "Wi-Fi" });
    await userEvent.setup().click(power);
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not turn Wi-Fi off.");
    expect(power).toBeChecked();
  });

  it("offers no Wi-Fi switch on a computer without Wi-Fi", () => {
    showPanel(reading(wired));
    expect(screen.queryByRole("switch")).toBeNull();
  });

  it("asks for the network's name only once Show network name is chosen", async () => {
    const calls = showPanel(reading({ ...wifi, name: null, nameAccess: "ask" }), { show_network_name: () => null });
    expect(screen.getByText("Wi-Fi")).toBeInTheDocument();
    expect(calls).toEqual([]);
    await userEvent.setup().click(screen.getByRole("button", { name: "Show network name" }));
    expect(calls.map(({ cmd }) => cmd)).toEqual(["show_network_name"]);
  });

  it("keeps Wi-Fi and stops asking once permission is refused", () => {
    showPanel(reading({ ...wifi, name: null, nameAccess: "refused" }));
    expect(screen.getByText("Wi-Fi")).toBeInTheDocument();
    expect(screen.getByText(/allow Nimble under Privacy & Security/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Show network name" })).toBeNull();
  });
});

it("writes speeds in the unit that fits", () => {
  const written = (bytes: number) => Object.values(speedParts(bytes)).join(" ");
  expect([0, 400, 99_940, 99_960, 999_600, 5_250_000, 2_100_000_000].map(written))
    .toEqual(["0 KB/s", "0.4 KB/s", "99.9 KB/s", "100 KB/s", "1.0 MB/s", "5.3 MB/s", "2.1 GB/s"]);
});
