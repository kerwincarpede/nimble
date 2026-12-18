import { emit } from "@tauri-apps/api/event";
import { mockWindows } from "@tauri-apps/api/mocks";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { mockCommands, type CommandHandlers } from "../../test/mockCommands";
import { bluetoothReadingEvent, type Bluetooth, type BluetoothDevice, type BluetoothReading, type BluetoothState } from "./api";
import { BluetoothPanel } from "./BluetoothPanel";
import { BluetoothReadings, BluetoothWidget } from "./BluetoothWidget";

const buds: BluetoothDevice = { id: "buds", name: "Buds", kind: "audio", connected: true, battery: 80, switchable: true };
const mouse: BluetoothDevice = { id: "mouse", name: "Mouse", kind: "mouse", connected: false, battery: null, switchable: true };

function reading(bluetooth: Bluetooth | null, revision = 1): BluetoothReading {
  return { revision, bluetooth };
}

const state = (state: BluetoothState, devices: BluetoothDevice[] = []): Bluetooth => ({ state, devices });

function showWidget(bluetooth: Bluetooth | null, glyph = false, onOpen = () => {}) {
  return render(
    <BluetoothReadings value={reading(bluetooth)}><BluetoothWidget glyph={glyph} expanded={false} onOpen={onOpen} /></BluetoothReadings>,
  );
}

function panel(bluetooth: Bluetooth | null) {
  return <BluetoothReadings value={reading(bluetooth)}><BluetoothPanel /></BluetoothReadings>;
}

function showPanel(bluetooth: Bluetooth | null, commands: CommandHandlers = {}) {
  const calls = mockCommands(commands);
  return { calls, ...render(panel(bluetooth)) };
}

const row = (name: string) => screen.getByText(name).closest("li")!;

beforeEach(() => mockWindows("bar-local"));

describe("Bluetooth widget", () => {
  it.each([
    ["off", state("off", [mouse]), "Bluetooth: Off"],
    ["on", state("on", [mouse]), "Bluetooth: On"],
    ["connected", state("connected", [buds, { ...mouse, connected: true }]), "Bluetooth: Connected to Buds (80%), Mouse"],
    ["waiting for permission", state("waiting"), "Bluetooth: Waiting for permission"],
    ["refused", state("refused"), "Bluetooth: Not allowed"],
  ])("names the %s state in every theme", (_, bluetooth, name) => {
    for (const glyph of [false, true]) {
      const { unmount } = showWidget(bluetooth, glyph);
      expect(screen.getByRole("button", { name })).toHaveAttribute("title", name);
      unmount();
    }
  });

  it.each([["off", true, false], ["on", false, false], ["connected", false, true]] as const)("draws %s with its own shape", (is, slash, link) => {
    for (const glyph of [false, true]) {
      const { container, unmount } = showWidget(state(is), glyph);
      expect(container.querySelector(".bar-bluetooth-slash") !== null).toBe(slash);
      expect(container.querySelector(".bar-bluetooth-link") !== null).toBe(link);
      unmount();
    }
  });

  it("is left out where the computer has no Bluetooth", () => {
    showWidget(null);
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("opens the panel", async () => {
    const onOpen = vi.fn();
    showWidget(state("on"), false, onOpen);
    await userEvent.setup().click(screen.getByRole("button", { name: "Bluetooth: On" }));
    expect(onOpen).toHaveBeenCalledWith(screen.getByRole("button", { name: "Bluetooth: On" }));
  });

  it("follows each change the system reports", async () => {
    mockCommands({ bluetooth_reading: () => reading(state("on")) });
    render(<BluetoothReadings><BluetoothWidget expanded={false} onOpen={() => {}} /></BluetoothReadings>);
    expect(await screen.findByRole("button", { name: "Bluetooth: On" })).toBeInTheDocument();
    await act(() => emit(bluetoothReadingEvent("bar-local"), reading(state("connected", [buds]), 2)));
    expect(screen.getByRole("button", { name: "Bluetooth: Connected to Buds (80%)" })).toBeInTheDocument();
    await act(() => emit(bluetoothReadingEvent("bar-local"), reading(state("off"), 3)));
    expect(screen.getByRole("button", { name: "Bluetooth: Off" })).toBeInTheDocument();
  });
});

it("reads again when its bar returns, having missed a change while hidden", async () => {
  let now = reading(state("connected", [buds]));
  const calls = mockCommands({ bluetooth_reading: () => now });
  render(<BluetoothReadings><BluetoothWidget expanded={false} onOpen={() => {}} /></BluetoothReadings>);
  await screen.findByRole("button", { name: /Buds/ });
  now = reading(state("off"), 2);
  await act(() => emit("bar://bluetooth-reading/bar-local/again"));
  expect(await screen.findByRole("button", { name: "Bluetooth: Off" })).toBeInTheDocument();
  expect(calls).toHaveLength(2);
});

describe("Bluetooth panel", () => {
  it("lists each paired device with its connection and battery", () => {
    showPanel(state("connected", [buds, mouse]));
    const devices = within(screen.getByRole("list", { name: "Paired devices" })).getAllByRole("listitem");
    expect(devices).toHaveLength(2);
    expect(devices[0]).toHaveTextContent("BudsConnected, 80% battery");
    expect(devices[1]).toHaveTextContent("MouseNot connected");
  });

  it("connects and disconnects a device, one request at a time", async () => {
    const user = userEvent.setup();
    let finish = () => {};
    const { calls, rerender } = showPanel(state("connected", [buds, mouse]), {
      set_bluetooth_connected: () => new Promise<null>((resolve) => { finish = () => resolve(null); }),
    });
    await user.click(screen.getByRole("button", { name: "Connect Mouse" }));
    await user.click(screen.getByRole("button", { name: "Connecting…" }));
    expect(calls).toEqual([{ cmd: "set_bluetooth_connected", payload: { id: "mouse", connected: true } }]);
    rerender(panel(state("connected", [buds, { ...mouse, connected: true }])));
    await act(async () => finish());
    expect(screen.getByRole("button", { name: "Disconnect Mouse" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Disconnect Buds" }));
    expect(screen.getByRole("button", { name: "Disconnecting…" })).toBeInTheDocument();
    expect(calls[calls.length - 1]).toEqual({ cmd: "set_bluetooth_connected", payload: { id: "buds", connected: false } });
  });

  it("says beside the device why it did not connect, until it does", async () => {
    const { rerender } = showPanel(state("connected", [buds, mouse]), {
      set_bluetooth_connected: () => { throw "Could not connect. Check that it is on and nearby."; },
    });
    await userEvent.setup().click(screen.getByRole("button", { name: "Connect Mouse" }));
    expect(await within(row("Mouse")).findByRole("alert")).toHaveTextContent("Could not connect. Check that it is on and nearby.");
    expect(within(row("Buds")).queryByRole("alert")).toBeNull();
    expect(screen.getByRole("button", { name: "Connect Mouse" })).toBeInTheDocument();
    rerender(panel(state("connected", [buds, { ...mouse, connected: true }])));
    expect(screen.queryByRole("alert")).toBeNull();
    rerender(panel(state("connected", [buds, mouse])));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("offers no button for a device the system does not let apps switch", () => {
    showPanel(state("connected", [buds, { ...mouse, switchable: false }]));
    expect(within(row("Mouse")).queryByRole("button")).toBeNull();
    expect(screen.getByRole("button", { name: "Disconnect Buds" })).toBeInTheDocument();
    expect(screen.getByText(/can’t connect or disconnect some of these devices/)).toBeInTheDocument();
  });

  it.each([
    ["is off", state("off", [{ ...mouse, switchable: false }]), /Bluetooth is off/],
    ["has no paired devices", state("on"), /No paired devices/],
    ["waits for permission", state("waiting"), /choose Allow when macOS asks/],
    ["was refused permission", state("refused"), /allow Nimble under Privacy & Security → Bluetooth/],
    ["cannot be read", null, /Bluetooth unavailable/],
  ])("explains when Bluetooth %s", (_, bluetooth, note) => {
    showPanel(bluetooth);
    expect(screen.getByText(note)).toBeInTheDocument();
    expect(screen.getAllByRole("button").map((button) => button.textContent)).toEqual(["Open Bluetooth settings"]);
  });

  it("turns Bluetooth off and shows the switch as the system has it", async () => {
    const { calls, rerender } = showPanel(state("connected", [buds]), { set_bluetooth_on: () => null });
    const power = screen.getByRole("switch", { name: "Bluetooth" });
    expect(power).toBeChecked();
    await userEvent.setup().click(power);
    expect(calls).toEqual([{ cmd: "set_bluetooth_on", payload: { on: false } }]);
    expect(power).not.toBeChecked();
    expect(power).toHaveAttribute("aria-busy", "true");
    rerender(panel(state("off", [{ ...buds, connected: false, switchable: false }])));
    expect(power).not.toBeChecked();
    expect(power).not.toHaveAttribute("aria-busy");
  });

  it("says why Bluetooth did not turn on and leaves the switch off", async () => {
    showPanel(state("off"), { set_bluetooth_on: () => { throw "Could not turn Bluetooth on. Try Bluetooth settings."; } });
    const power = screen.getByRole("switch", { name: "Bluetooth" });
    await userEvent.setup().click(power);
    expect(await screen.findByRole("alert")).toHaveTextContent("Could not turn Bluetooth on.");
    expect(power).not.toBeChecked();
    expect(power).not.toHaveAttribute("aria-busy");
  });

  it.each([["waiting"], ["refused"]] as const)("offers no switch while permission is %s", (waiting) => {
    showPanel(state(waiting));
    expect(screen.queryByRole("switch")).toBeNull();
  });

  it("offers no switch without Bluetooth", () => {
    showPanel(null);
    expect(screen.queryByRole("switch")).toBeNull();
  });

  it("opens the system's Bluetooth settings and reports a failure", async () => {
    const user = userEvent.setup();
    const { calls } = showPanel(state("on"), {
      open_bluetooth_settings: () => { throw "No Bluetooth settings app is installed."; },
    });
    await user.click(screen.getByRole("button", { name: "Open Bluetooth settings" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No Bluetooth settings app is installed.");
    expect(calls.map(({ cmd }) => cmd)).toEqual(["open_bluetooth_settings"]);
  });
});
