import type { CSSProperties, ReactNode } from "react";
import { Icon } from "../app/icons";
import type { BarLayout } from "./api";
import type { PresetValues } from "./preset";
import { WIDGETS } from "./widgets";
import "@fontsource-variable/geist";
import "./bar-preview.css";

const DEFAULT_READINGS = WIDGETS.filter((widget) => widget.defaultEnabled).map((widget) => widget.id);

const READINGS: Record<string, ReactNode> = {
  frontApp: <><Icon name="app" />Editor</>,
  ai: <><i className="bp-ring" />62%</>,
  cpu: <><b>CPU</b>12%</>,
  memory: <><b>MEM</b>48%</>,
  battery: <><i className="bp-batt" />100%</>,
  volume: <><b>VOL</b>60</>,
  clock: <><span className="bp-date">Thu 14 May</span>09:41</>,
};

function previewStyle(v: PresetValues): CSSProperties {
  return {
    "--capH": `${v.capH}px`, "--capR": `${v.capR}px`, "--gap": `${v.gap}px`, "--capPad": `${v.capPad}px`, "--itemGap": `${v.itemGap}px`,
    "--inset": `${v.inset}px`, "--edge": `${v.edge}px`, "--size": `${v.size}px`, "--weight": v.weight, "--tracking": `${v.tracking}em`,
    "--blur": `${v.blur}px`, "--tint": v.tint, "--sat": v.sat, "--rim": v.rim, "--edgeA": v.edgeA, "--shadow": v.shadow, "--spec": v.spec,
    "--flare": `${v.flare}px`, "--sleeveR": `${v.sleeveR}px`, "--sleevePad": `${v.sleevePad}px`, "--camPad": `${v.camPad}px`,
    "--slot": `${v.slot}px`, "--slotH": `${v.slotH}px`, "--slotR": `${v.slotR}px`, "--extH": `${v.extH}px`,
    "--speed": v.speed, "--stagger": `${v.stagger}ms`,
  } as CSSProperties;
}

export interface BarNumbers {
  numbers: number[];
  current: number;
}

const SAMPLE_NUMBERS: BarNumbers = { numbers: [1, 2, 3, 4], current: 1 };

export default function BarPreview({ values, notched = false, layout = "auto", readings = DEFAULT_READINGS, workspaces = SAMPLE_NUMBERS, size, opening = 0 }: {
  values: PresetValues;
  notched?: boolean;
  layout?: BarLayout | "auto";
  readings?: string[];
  workspaces?: BarNumbers;
  size?: "big" | "thumb" | "strip";
  opening?: number;
}) {
  const { numbers, current } = workspaces.numbers.length ? workspaces : SAMPLE_NUMBERS;
  const drawn = layout === "auto" ? "capsules" : layout;
  const left: string[] = readings.filter((id) => id === "frontApp" || id === "ai");
  const right = readings.filter((id) => id in READINGS && !left.includes(id));
  const showNumbers = readings.includes("workspaces");
  const atNotch = showNumbers && (drawn === "notch-tab" || values.wsPlace === "notch" || (values.wsPlace === "auto" && notched));
  const half = Math.ceil(numbers.length / 2);
  const slots = (from: number, to?: number) => (
    <span className="bp-nums">{numbers.slice(from, to).map((number) => <i key={number} className={number === current ? "on" : undefined}>{number}</i>)}</span>
  );
  const item = (id: string) => <span key={id} className={`bp-item k-${id}`}>{READINGS[id]}</span>;
  const capsules = (ids: string[]) => {
    if (!ids.length) return null;
    if (values.group === "separate" || values.group === "tabs") return ids.map((id) => <span key={id} className={`bp-cap k-${id}`}>{item(id)}</span>);
    return <span className={`bp-cap${values.group === "tray" ? " tray" : ""}${values.dividers ? " div" : ""}`}>{ids.map(item)}</span>;
  };
  const camera = <span className={`bp-cam${notched || values.extCam ? "" : " none"}`} />;
  const notch = atNotch
    ? <div className="bp-notch"><span className="bp-sleeve">{slots(0, half)}{camera}{slots(half)}</span></div>
    : notched ? <div className="bp-notch"><span className="bp-cam" /></div> : null;
  const aside = showNumbers && !atNotch ? slots(0) : null;
  const rail = drawn === "rail-left" || drawn === "rail-right";
  const body = () => {
    if (rail) return <>
      <div className="bp-rail">{showNumbers && slots(0)}{[...left, ...right].map((id) => <span key={id} className="bp-cap">{item(id)}</span>)}</div>
      {notched && <div className="bp-notch"><span className="bp-cam" /></div>}
    </>;
    if (drawn === "full") return <>
      <div className="bp-full">{aside}{left.map(item)}<span className="bp-spacer" />{right.map(item)}</div>
      {notch}
    </>;
    return (
      <div className={`bp-row${drawn === "centre-wing" || values.capAlign === "notch" ? " hug" : ""}`}>
        <span className="bp-side l">{aside}{capsules(left)}</span>{notch ?? <span />}<span className="bp-side r">{capsules(right)}</span>
      </div>
    );
  };
  const classes = [
    "bp", size, `t-${values.theme}`, `g-${values.group}`, `ink-${values.ink}`, `f-${values.font}`, `n-${values.nums}`, `cur-${values.cur}`,
    `sl-${values.sleeve}`, `lay-${drawn}`, `rail-${values.railAlign}`, notched ? "notched" : "external", rail && "tall", opening > 0 && "play-intro",
  ].filter(Boolean).join(" ");
  return <div key={opening} className={classes} style={previewStyle(values)} aria-hidden="true"><div className="bp-wall" />{body()}</div>;
}
