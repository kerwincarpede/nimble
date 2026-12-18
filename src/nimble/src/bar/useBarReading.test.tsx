import { emit } from "@tauri-apps/api/event";
import { mockWindows } from "@tauri-apps/api/mocks";
import { act, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { mockCommands } from "../test/mockCommands";
import { aiUsageEvent, type AiUsage } from "./ai-usage/api";
import * as aiFormat from "./ai-usage/format";
import { AiUsageReadings, AiUsageWidget } from "./ai-usage/AiUsageWidget";
import { bluetoothReadingEvent, type BluetoothReading } from "./bluetooth/api";
import * as bluetoothIcon from "./bluetooth/BluetoothIcon";
import { BluetoothReadings, BluetoothWidget } from "./bluetooth/BluetoothWidget";
import { DeviceReadings } from "./device/deviceReadings";
import { githubReadingEvent, type GithubReading } from "./github/api";
import * as githubIcon from "./github/GithubIcon";
import { GithubReadings, GithubWidget } from "./github/GithubWidget";
import { networkReadingEvent, type NetworkReading } from "./network/api";
import * as networkIcon from "./network/NetworkIcon";
import { NetworkReadings, NetworkWidget } from "./network/NetworkWidget";
import { teamsReadingEvent, type TeamsReading } from "./teams/api";
import * as teamsIcon from "./teams/TeamsIcon";
import { TeamsReadings, TeamsWidget } from "./teams/TeamsWidget";
import { barReadings, settleReading } from "./useBarReading";

describe("useBarReading", () => {
  it("keeps the earlier reference when only the revision advances", () => {
    const first = { revision: 1, value: { name: "Home", strength: 4 } };
    const same = settleReading(first, { revision: 2, value: { name: "Home", strength: 4 } });
    expect(same).toBe(first);

    const changed = settleReading(first, { revision: 3, value: { name: "Work", strength: 4 } });
    expect(changed).not.toBe(first);
    expect(changed.revision).toBe(3);
    expect(changed.value.name).toBe("Work");
  });

  it("does not redraw a consumer on an unchanged reading and still rejects stale revisions", async () => {
    mockWindows("bar-local");
    mockCommands({});
    type Sample = { revision: number; label: string };
    const event = (label: string) => `bar://probe-reading/${label}`;
    const channel = barReadings<Sample>({
      event,
      read: async () => ({ revision: 1, label: "Ready" }),
    });
    let draws = 0;
    function Probe() {
      draws += 1;
      return <span>{channel.useReading()?.label ?? "Loading"}</span>;
    }

    render(<channel.Readings><Probe /></channel.Readings>);
    expect(await screen.findByText("Ready")).toBeInTheDocument();
    const afterLoad = draws;

    await act(() => emit(event("bar-local"), { revision: 3, label: "Ready" }));
    expect(draws).toBe(afterLoad);

    await act(() => emit(event("bar-local"), { revision: 2, label: "Stale" }));
    expect(draws).toBe(afterLoad);
    expect(screen.getByText("Ready")).toBeInTheDocument();

    await act(() => emit(event("bar-local"), { revision: 4, label: "Updated" }));
    expect(screen.getByText("Updated")).toBeInTheDocument();
    expect(draws).toBe(afterLoad + 1);
  });

  it("keeps NetworkWidget from redrawing on unchanged readings or speed-only ticks", async () => {
    mockWindows("bar-local");
    const iconDraws = vi.spyOn(networkIcon, "NetworkIcon");
    try {
      const base: NetworkReading = {
        revision: 1,
        connection: { kind: "wifi", name: "Home", strength: 4, address: "192.168.1.20", nameAccess: null },
        wifiOn: null,
        speed: null,
      };
      mockCommands({ network_reading: () => base });

      render(<NetworkReadings><NetworkWidget expanded={false} onOpen={() => {}} /></NetworkReadings>);
      expect(await screen.findByRole("button", { name: /Home/ })).toBeInTheDocument();
      const afterLoad = iconDraws.mock.calls.length;
      expect(afterLoad).toBeGreaterThan(0);

      await act(() => emit(networkReadingEvent("bar-local"), structuredClone({ ...base, revision: 2 })));
      expect(iconDraws).toHaveBeenCalledTimes(afterLoad);

      await act(() => emit(networkReadingEvent("bar-local"), {
        ...structuredClone(base),
        revision: 3,
        speed: { download: 12_000, upload: 1_500 },
      }));
      expect(iconDraws).toHaveBeenCalledTimes(afterLoad);

      await act(() => emit(networkReadingEvent("bar-local"), {
        revision: 4,
        connection: { kind: "wired", name: "Ethernet", strength: null, address: "192.168.1.20", nameAccess: null },
        wifiOn: null,
        speed: null,
      }));
      expect(iconDraws).toHaveBeenCalledTimes(afterLoad + 1);
    } finally {
      iconDraws.mockRestore();
    }
  });

  it("keeps Bluetooth, Teams, GitHub and AI usage from redrawing on unchanged readings", async () => {
    mockWindows("bar-local");
    const bluetoothDraws = vi.spyOn(bluetoothIcon, "BluetoothIcon");
    const teamsDraws = vi.spyOn(teamsIcon, "TeamsIcon");
    const githubDraws = vi.spyOn(githubIcon, "GithubMark");
    const aiDraws = vi.spyOn(aiFormat, "summaryText");
    try {
      const bluetooth: BluetoothReading = { revision: 1, bluetooth: { state: "on", devices: [] } };
      const teams: TeamsReading = { revision: 1, status: { running: true, inCall: false, unread: { any: false, count: 0 } } };
      const github: GithubReading = { revision: 1, status: "empty", login: null, checkedAt: null, repositories: [] };
      const ai: AiUsage = {
        revision: 1,
        summary: { percent: 50, tone: "ok", stale: false, ageMinutes: 0, provider: "Claude", limit: "Weekly", balances: [] },
        providers: [],
        refresh: { configured: true, running: false },
        display: "lowest",
      };
      mockCommands({
        bluetooth_reading: () => bluetooth,
        teams_reading: () => teams,
        github_reading: () => github,
        ai_usage: () => ai,
      });

      render(
        <BluetoothReadings>
          <TeamsReadings>
            <GithubReadings>
              <AiUsageReadings>
                <BluetoothWidget expanded={false} onOpen={() => {}} />
                <TeamsWidget expanded={false} onOpen={() => {}} />
                <GithubWidget expanded={false} onOpen={() => {}} now={1_700_000_000} />
                <AiUsageWidget expanded={false} onClick={() => {}} />
              </AiUsageReadings>
            </GithubReadings>
          </TeamsReadings>
        </BluetoothReadings>,
      );
      expect(await screen.findByRole("button", { name: /Bluetooth/ })).toBeInTheDocument();
      expect(await screen.findByRole("button", { name: /Teams/ })).toBeInTheDocument();
      expect(await screen.findByRole("button", { name: /GitHub/ })).toBeInTheDocument();
      expect(await screen.findByRole("button", { name: /AI usage/ })).toBeInTheDocument();

      const before = {
        bluetooth: bluetoothDraws.mock.calls.length,
        teams: teamsDraws.mock.calls.length,
        github: githubDraws.mock.calls.length,
        ai: aiDraws.mock.calls.length,
      };
      expect(before.ai).toBeGreaterThan(0);

      await act(() => emit(bluetoothReadingEvent("bar-local"), structuredClone({ ...bluetooth, revision: 2 })));
      await act(() => emit(teamsReadingEvent("bar-local"), structuredClone({ ...teams, revision: 2 })));
      await act(() => emit(githubReadingEvent("bar-local"), structuredClone({ ...github, revision: 2 })));
      await act(() => emit(aiUsageEvent("bar-local"), structuredClone({ ...ai, revision: 2, providers: null })));

      expect({
        bluetooth: bluetoothDraws.mock.calls.length,
        teams: teamsDraws.mock.calls.length,
        github: githubDraws.mock.calls.length,
        ai: aiDraws.mock.calls.length,
      }).toEqual(before);
    } finally {
      bluetoothDraws.mockRestore();
      teamsDraws.mockRestore();
      githubDraws.mockRestore();
      aiDraws.mockRestore();
    }
  });

  it("keeps DeviceReadings from notifying listeners when a newer revision is unchanged", () => {
    const readings = new DeviceReadings();
    const listener = vi.fn();
    readings.subscribe(listener);
    const sample = {
      revision: 1,
      clock: { time: "9:41", minuteMs: 1_700_000_000_000, offsetSeconds: 0, firstWeekday: 1 },
      battery: { percent: 80, power: { kind: "discharging" as const, minutes: 240 } },
      audio: null,
      displayAwake: null,
    };
    readings.observe(sample);
    expect(listener).toHaveBeenCalledTimes(1);

    readings.observe(structuredClone({ ...sample, revision: 3 }));
    expect(listener).toHaveBeenCalledTimes(1);

    readings.observe(structuredClone({ ...sample, revision: 2, battery: { percent: 10, power: { kind: "discharging", minutes: 10 } } }));
    expect(listener).toHaveBeenCalledTimes(1);
    expect(readings.current()?.battery?.percent).toBe(80);
  });
});
