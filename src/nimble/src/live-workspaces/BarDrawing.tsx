import type { CSSProperties, ReactNode } from "react";
import { Icon } from "../app/icons";
import type { PresetBar } from "../bar/api";
import { CAPSULE_ICON } from "./capsuleIcons";

/** What the drawn bars show: this computer's Workspace numbers, its front app and the time. */
export interface BarSample {
  numbers: number[];
  current: number;
  app?: string;
  now?: Date;
  /** Each capsule's Display option, such as Dots for Workspaces or Time only for the clock. */
  formats?: Record<string, string>;
}

/** Readings the drawings show beside their icons, as in the design. */
const READING: Record<string, string> = { cpu: "12%", memory: "48%", battery: "86%", volume: "60", aiUsage: "62%", network: "2 MB/s" };

function clock(now: Date, vertical: boolean, timeOnly = false): ReactNode {
  const hours = String(now.getHours()).padStart(2, "0");
  const minutes = String(now.getMinutes()).padStart(2, "0");
  if (vertical) return <span className="wb-stack"><b>{hours}</b><b>{minutes}</b></span>;
  if (timeOnly) return <b>{hours}:{minutes}</b>;
  const day = now.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "short" });
  return <b>{day.replace(",", "")}  {hours}:{minutes}</b>;
}

function Numbers({ numbers, current, format }: { numbers: number[]; current: number; format?: string }) {
  const label = (number: number) => format === "dots" ? "" : format === "names" && number === 1 ? "Main" : format === "names" && number === 2 ? "Dev" : number;
  return <span className="wb-nums" data-format={format}>{numbers.map((number) => <i key={number} className={number === current ? "on" : undefined}>{label(number)}</i>)}</span>;
}

/** One capsule's content: Workspace numbers, the front app's name, the time, or a reading with its icon. */
function Capsule({ id, sample, vertical }: { id: string; sample: BarSample; vertical: boolean }) {
  const format = sample.formats?.[id];
  if (id === "workspaces") return <Numbers numbers={sample.numbers} current={sample.current} format={vertical && format === "names" ? undefined : format} />;
  if (id === "clock") return <span className="wb-cap k-clock">{clock(sample.now ?? new Date(), vertical, format === "timeOnly")}</span>;
  if (id === "frontApp") return <span className="wb-cap k-frontApp"><Icon name="app" />{!vertical && <b>{sample.app ?? "Editor"}</b>}</span>;
  return <span className={`wb-cap k-${id}`}><Icon name={CAPSULE_ICON[id] ?? "blank"} />{READING[id] && format !== "compact" && <b>{READING[id]}</b>}</span>;
}

/**
 * A preset's bar drawn as the real bar: floating, full length, Islands or a fit pill, with each zone's
 * capsules holding their content, and on a notched display's top edge the Workspaces around the camera.
 * Every size is a multiple of `--u`, one screen pixel, so the same drawing serves the overview's screens
 * and the close-ups at actual size.
 */
/** In the editor, capsules in a drawing select their settings. */
export interface BarSelect {
  selected: string | null;
  onSelect: (capsule: string) => void;
  nameOf: (capsule: string) => string;
}

export function BarDrawing({ bar, side, notched, notchWidth, sample, select }: {
  bar: PresetBar; side: string; notched?: boolean;
  /** The camera notch's width the display reports, in pixels: the gap the Workspaces sit either side of. */
  notchWidth?: number;
  sample: BarSample; select?: BarSelect;
}) {
  const vertical = side === "left" || side === "right";
  const thickness = bar.thickness ?? (vertical ? 44 : 36);
  const margin = bar.length === "full" ? 0 : bar.margin ?? 8;
  const style = { "--t": thickness, "--m": margin, "--r": bar.length === "full" ? 0 : bar.radius ?? 12 } as CSSProperties;
  const capsule = (id: string, content: ReactNode) => select
    ? <button key={id} type="button" className="wb-select" aria-pressed={select.selected === id}
      aria-label={`Select ${select.nameOf(id)}`} onClick={() => select.onSelect(id)}>{content}</button>
    : <span key={id} className="wb-item">{content}</span>;
  const zone = (ids: string[] = []) => ids.map((id) => capsule(id, <Capsule id={id} sample={sample} vertical={vertical} />));
  const hidden = select ? undefined : true;
  const atNotch = notched && side === "top";
  const camera = notchWidth && notchWidth > 0 ? { width: `calc(var(--u) * ${Math.round(notchWidth)})` } : undefined;
  if (atNotch) {
    const all = [...(bar.start ?? []), ...(bar.centre ?? []), ...(bar.end ?? [])];
    const numbers = sample.numbers;
    const half = Math.ceil(numbers.length / 2);
    const left = (bar.start ?? []).filter((id) => id !== "workspaces");
    const right = [...(bar.centre ?? []), ...(bar.end ?? [])].filter((id) => id !== "workspaces");
    return <span className="wb" data-side={side} data-length="notch" style={style} aria-hidden={hidden} data-select={select ? "" : undefined}>
      {left.length > 0 && <span className="wb-pill wb-start">{zone(left)}</span>}
      <span className="wb-notch">
        {all.includes("workspaces") && capsule("workspaces", <>
          <Numbers numbers={numbers.slice(0, half)} current={sample.current} format={sample.formats?.workspaces} />
          <i className="wb-cam" style={camera} />
          <Numbers numbers={numbers.slice(half)} current={sample.current} format={sample.formats?.workspaces} />
        </>)}
        {!all.includes("workspaces") && <i className="wb-cam" style={camera} />}
      </span>
      {right.length > 0 && <span className="wb-pill wb-end">{zone(right)}</span>}
    </span>;
  }
  if (bar.length === "islands") {
    return <span className="wb" data-side={side} data-length="islands" style={style} aria-hidden={hidden} data-select={select ? "" : undefined}>
      {(["start", "centre", "end"] as const).map((key) => (bar[key]?.length ?? 0) > 0
        ? <span key={key} className={`wb-pill wb-${key}`}>{zone(bar[key])}</span> : <span key={key} />)}
    </span>;
  }
  if (bar.length === "fit") {
    return <span className="wb" data-side={side} data-length="fit" style={style} aria-hidden={hidden} data-select={select ? "" : undefined}>
      <span className="wb-pill wb-centre">{zone([...(bar.start ?? []), ...(bar.centre ?? []), ...(bar.end ?? [])])}</span>
    </span>;
  }
  return <span className="wb" data-side={side} data-length={bar.length} style={style} aria-hidden={hidden} data-select={select ? "" : undefined}>
    <span className="wb-strip">
      <span className="wb-zone wb-start">{zone(bar.start)}</span>
      <span className="wb-zone wb-centre">{zone(bar.centre)}</span>
      <span className="wb-zone wb-end">{zone(bar.end)}</span>
    </span>
  </span>;
}
