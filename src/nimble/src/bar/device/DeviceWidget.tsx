import { memo } from "react";
import { useHost } from "../../app/platform";
import { BatteryGlyph, VolumeGlyph } from "../glyphs/Glyphs";
import { ReadingRing } from "../glyphs/ReadingRing";
import { batteryPower } from "./batteryPower";
import { batteryStatus, clockDate, clockShortDate, stackedTime } from "./format";
import { useDeviceReading } from "./useDeviceReading";
import "./device.css";

export type DeviceWidgetId = "battery" | "volume" | "clock";

export function BatteryIcon({ percent, charging }: { percent: number; charging: boolean }) {
  return (
    <svg className="bar-device-icon bar-battery-icon" viewBox="0 0 24 16" aria-hidden="true">
      <rect x="1" y="3" width="20" height="10" rx="2.5" fill="none" stroke="currentColor" />
      <path d="M23 6v4" stroke="currentColor" strokeLinecap="round" />
      <rect className="bar-battery-level" x="3" y="5" width={16 * Math.max(percent, 6) / 100} height="6" rx="1" fill="currentColor" opacity={charging ? 0.45 : 1} />
      {charging && <path d="M12 4 8.5 8.7H11L10 12l3.5-4.7H11z" fill="currentColor" />}
    </svg>
  );
}

const SPEAKER_MUTED = (
  <svg className="bar-device-icon bar-speaker-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d="M2 6h2.5L8 3v10L4.5 10H2z" />
    <path d="m10.5 6 4 4m0-4-4 4" />
  </svg>
);

const SPEAKER_UNMUTED = (
  <svg className="bar-device-icon bar-speaker-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d="M2 6h2.5L8 3v10L4.5 10H2z" />
    <path d="M10.3 6a3 3 0 0 1 0 4M12.3 4a5.7 5.7 0 0 1 0 8" />
  </svg>
);

export function SpeakerIcon({ muted }: { muted: boolean }) {
  return muted ? SPEAKER_MUTED : SPEAKER_UNMUTED;
}

export const DeviceWidget = memo(function DeviceWidget({ kind, date: dateLength, stacked = false, glyph = false, ring = false, expanded, onOpen }: {
  kind: DeviceWidgetId;
  date: "full" | "short" | "none";
  /** Stacks the clock for a side bar. */
  stacked?: boolean;
  glyph?: boolean;
  ring?: boolean;
  expanded: boolean;
  onOpen: (trigger: HTMLButtonElement) => void;
}) {
  const reading = useDeviceReading();
  const { platform } = useHost();
  if (!reading) return null;
  const { clock, battery, audio } = reading;
  const ringed = (percent: number | null, icon: React.ReactNode) => ring ? <ReadingRing percent={percent}>{icon}</ReadingRing> : icon;
  let title: string;
  let content: React.ReactNode;
  let power: string | undefined;
  switch (kind) {
    case "clock": {
      if (!clock) return null;
      const date = clockDate(clock);
      title = `Clock: ${clock.time}, ${date}`;
      const parts = stacked && dateLength !== "none" ? stackedTime(clock.time) : null;
      const time = stacked ? clock.time.replace(/\s+/g, " ") : clock.time;
      content = parts
        ? <span className="bar-device-stack" aria-hidden="true">
          <span className="bar-device-date">{clockShortDate(clock)}</span>
          <span>{parts[0]}</span><span>{parts[1]}</span>
        </span>
        : dateLength === "none" ? <span>{time}</span>
        : <><span className="bar-device-date">{dateLength === "full" ? date : clockShortDate(clock)}</span><span>{time}</span></>;
      break;
    }
    case "battery": {
      if (!battery) return null;
      title = `Battery: ${battery.percent}%. ${batteryStatus(battery, platform)}`;
      power = batteryPower(battery);
      content = glyph ? ringed(battery.percent, <BatteryGlyph battery={battery} />)
        : <>{ringed(battery.percent, <BatteryIcon percent={battery.percent} charging={battery.power.kind === "charging"} />)}<span>{battery.percent}<span className="bar-device-unit">%</span></span></>;
      break;
    }
    case "volume": {
      if (!audio && platform !== "macos") return null;
      const volume = audio?.volume;
      title = `${volume == null ? "Volume unavailable" : `Volume: ${volume}%`}${audio?.muted ? ", muted" : ""}`;
      if (glyph) {
        title = !audio ? "Volume: no sound output" : audio.volume == null ? `Volume: level unavailable${audio.muted ? ", muted" : ""}` : title;
        content = ringed(volume ?? null, <VolumeGlyph audio={audio} />);
        break;
      }
      content = <>{ringed(volume ?? null, <SpeakerIcon muted={audio?.muted === true} />)}<span>{volume == null ? "—" : <>{volume}<span className="bar-device-unit">%</span></>}</span></>;
      break;
    }
  }
  return (
    <button type="button" className={`bar-slot bar-device-widget bar-device-${kind}`} aria-label={title}
      title={glyph ? title : undefined} data-glyph={glyph || undefined} data-muted={kind === "volume" && audio?.muted || undefined}
      aria-haspopup="dialog" aria-expanded={expanded} data-power={power} data-panel-trigger onClick={(event) => onOpen(event.currentTarget)}>
      {content}
    </button>
  );
});
