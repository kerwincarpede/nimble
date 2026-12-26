import { useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import type { WorkspaceLayout } from "../../live-workspaces/api";
import { layoutTitle } from "../../live-workspaces/zones/settings";
import { barBringWindow, type LayoutNotice } from "../api";
import { notchPath } from "../notchPath";
import { islandNotice, type IslandNoticeSpace, type IslandSpan } from "./islandNotice";
import { choiceWidth, markerAt, miniClip, noticeLayouts, noticeMiddle, noticeShape, noticeTiming, type NoticeSpace } from "./layoutNotice";
import "./notice.css";

interface Props {
  notice: LayoutNotice;
  open: boolean;
  speed: number;
  camera: { width: number; height: number };
  blackCentre: boolean;
  corner: number;
  flare: number;
  fullBar: boolean;
  capsules?: boolean;
  ears?: boolean;
  floats?: boolean;
  covers?: boolean;
}

const HANG_OVERLAP = 1;
const SLEEVE_EDGE = 4;
const ROOMY_CHOICE = 92;
const CLEAR_OF_READINGS = 16;
const READINGS = ".bar-cap:not(.bar-preset-workspaces, :empty)";

function noticeLabel({ layout, zoneLayoutName, sent, step }: LayoutNotice) {
  if (sent) return `${sent.app} went to ${sent.workspace}`;
  if (step) return step;
  const name = layout === "zones" && zoneLayoutName ? `, ${zoneLayoutName}` : "";
  return `Layout: ${layoutTitle(layout)}${name}`;
}

export function LayoutAnnouncement({ notice }: { notice: LayoutNotice | null }) {
  return <span className="visually-hidden" role="status">{notice && noticeLabel(notice)}</span>;
}

function Mini({ layout }: { layout?: WorkspaceLayout }) {
  return (
    <span className="bar-notice-mini" data-layout={layout}>
      <svg viewBox="0 0 32 21">
        {[0.5, 11.7, 22.9].map((x) => <rect key={x} x={x} y=".5" width="8.6" height="20" rx="2.5" />)}
      </svg>
      {[2, 1, 0].flatMap((index) => [true, false].map((edge) => (
        <i key={`${index}:${edge}`} data-window={index} data-edge={edge || undefined}
          style={layout && { clipPath: miniClip(layout, index, edge) }} />
      )))}
    </span>
  );
}

function pose(card: HTMLElement, layout: WorkspaceLayout) {
  const mini = card.querySelector<HTMLElement>(".bar-notice-live .bar-notice-mini");
  if (!mini) return;
  mini.dataset.layout = layout;
  for (const part of mini.querySelectorAll("i")) {
    part.style.clipPath = miniClip(layout, Number(part.dataset.window), part.dataset.edge !== undefined);
  }
}

type MeasuredSpace = NoticeSpace & { middle: number | null; within?: IslandSpan };

function measure(card: HTMLElement, { camera, blackCentre, corner, flare, fullBar, capsules, notice }: Props): MeasuredSpace {
  const bar = card.parentElement;
  const box = bar?.getBoundingClientRect();
  const centre = bar?.querySelector(":scope > .bar-centre");
  const space = { cameraWidth: camera.width, cameraHeight: camera.height, black: blackCentre, corner, flare };
  const themed = bar?.classList.contains("bar-preset") ? bar : null;
  if (box && themed && !camera.width) return underThemedBar(themed, box, space, notice.style === "bar");
  if (box && themed && notice.style === "bar") return besideCamera(themed, box, space, capsules);
  if (box && themed) {
    const surface = themed.querySelector(".bar-preset-surface")?.getBoundingClientRect();
    const holder = capsules ? themed.querySelector(".bar-theme-sleeve")?.getBoundingClientRect() : surface;
    if (holder) {
      const bottom = Math.max(camera.height, holder.bottom - box.top);
      return { ...space, black: true, centre: { width: holder.width, bottom, numbers: 0 }, middle: null };
    }
  }
  const around = centre?.getBoundingClientRect();
  if (!box || (!centre && !fullBar)) return { ...space, centre: null, middle: null };
  const middle = around ? around.left + around.width / 2 : box.left + box.width / 2;
  return {
    ...space,
    centre: {
      width: fullBar ? box.width : (around?.width ?? 0),
      bottom: fullBar ? box.height : (around?.bottom ?? box.top) - box.top,
      numbers: around?.width ?? 0,
    },
    middle: !around ? null : middle - box.left,
  };
}

function opensUp(bar: Element | null, inBar: boolean) {
  return !inBar && bar?.classList.contains("bar-preset") === true && bar.getAttribute("data-side") === "bottom";
}

function underThemedBar(bar: Element, box: DOMRect, space: Omit<NoticeSpace, "centre">, inBar: boolean): MeasuredSpace {
  const surface = bar.querySelector(".bar-preset-surface, .bar-preset-island")?.getBoundingClientRect();
  const numbers = bar.querySelector(".bar-preset-workspaces")?.getBoundingClientRect();
  const splitAtCamera = bar.querySelector(".bar-preset-workspaces[data-half]") !== null;
  const reach = opensUp(bar, inBar) ? box.bottom - (surface?.top ?? box.top) : (surface?.bottom ?? box.bottom) - box.top;
  return {
    ...space,
    black: true,
    centre: { width: box.width, bottom: reach, numbers: numbers?.width ?? 0 },
    middle: splitAtCamera && !inBar ? null : numbers ? numbers.left + numbers.width / 2 - box.left : null,
    ...(inBar && surface ? { within: { left: surface.left - box.left, right: surface.right - box.left } } : {}),
  };
}

function besideCamera(bar: Element, box: DOMRect, space: Omit<NoticeSpace, "centre">, capsules = false): MeasuredSpace {
  const middle = box.width / 2;
  const halves = [...bar.querySelectorAll(".bar-preset-workspaces, .bar-theme-sleeve .bar-workspace-row")].map((half) => half.getBoundingClientRect()).filter(({ width: drawn }) => drawn > 0);
  const housing = bar.querySelector(capsules ? ".bar-theme-sleeve" : ".bar-preset-surface")?.getBoundingClientRect();
  const reach = Math.max(0, ...halves.flatMap(({ left, right }) => [middle - (left - box.left), right - box.left - middle]));
  const width = 2 * (reach + SLEEVE_EDGE);
  return { ...space, centre: { width, bottom: Math.max(space.cameraHeight, (housing?.bottom ?? box.top) - box.top), numbers: width }, middle: null };
}

function around(elements: Element[], origin: number): IslandSpan | null {
  const boxes = elements.map((element) => element.getBoundingClientRect()).filter(({ width }) => width > 0);
  if (!boxes.length) return null;
  return {
    left: Math.min(...boxes.map((box) => box.left)) - origin,
    right: Math.max(...boxes.map((box) => box.right)) - origin,
  };
}

function islandSpace(bar: HTMLElement, camera: Props["camera"]): IslandNoticeSpace | null {
  const rows = [...bar.querySelectorAll(".bar-preset-workspaces")];
  const islands = rows.flatMap((row) => row.closest(".bar-preset-island") ?? []);
  const box = bar.getBoundingClientRect();
  const workspaces = around(rows, box.left);
  const island = around(islands, box.left);
  if (!workspaces || !island) return null;
  const { top, bottom } = islands[0].getBoundingClientRect();
  const edge = bar.dataset.side === "bottom" ? "bottom" : "top";
  const style = getComputedStyle(bar);
  const length = (name: string) => Number.parseFloat(style.getPropertyValue(name)) || 0;
  return {
    bar: { width: box.width, height: box.height },
    edge,
    inset: edge === "top" ? { near: top - box.top, far: bottom - box.top } : { near: box.bottom - bottom, far: box.bottom - top },
    margin: length("--preset-margin"),
    workspaces,
    island,
    camera: camera.width ? { middle: box.width / 2 + length("--bar-camera-offset"), width: camera.width } : null,
  };
}

function readingsWithin(bar: HTMLElement, left: number, right: number) {
  return [...bar.querySelectorAll(READINGS)].some((reading) => {
    const box = reading.getBoundingClientRect();
    return box.width > 0 && box.right > left && box.left < right;
  });
}

function floatingSpace(bar: HTMLElement, need: number, { notice, camera, capsules, ears, floats }: Props): IslandNoticeSpace | null {
  const surface = bar.querySelector(".bar-preset-surface")?.getBoundingClientRect();
  const rows = [...bar.querySelectorAll(".bar-preset-workspaces")];
  if (notice.style === "bar" || !surface) return null;
  const style = getComputedStyle(bar);
  const length = (name: string) => Number.parseFloat(style.getPropertyValue(name)) || 0;
  const box = bar.getBoundingClientRect();
  const pieces = ears && camera.width ? around([...bar.querySelectorAll(".bar-preset-zone")], box.left) : null;
  const body = pieces ?? { left: surface.left - box.left, right: surface.right - box.left };
  const workspaces = around(rows, box.left) ?? body;
  const holder = capsules ? workspaces : body;
  const middle = camera.width || bar.dataset.length === "fit"
    ? box.width / 2 + (camera.width && length("--bar-camera-offset"))
    : (workspaces.left + workspaces.right) / 2;
  const curve = length("--preset-radius");
  const reach = need / 2 + CLEAR_OF_READINGS;
  const fits = capsules && camera.width
    ? !readingsWithin(bar, box.left + middle - reach, box.left + middle + reach)
    : (rows.length > 0 || !capsules) && (bar.dataset.length === "full" || (middle - need / 2 >= holder.left + curve && middle + need / 2 <= holder.right - curve));
  if (fits && !floats) return null;
  const edge = bar.dataset.side === "bottom" ? "bottom" : "top";
  return {
    bar: { width: box.width, height: box.height },
    edge,
    inset: edge === "top"
      ? { near: surface.top - box.top, far: Math.max(camera.height, surface.bottom - box.top) }
      : { near: box.bottom - surface.bottom, far: box.bottom - surface.top },
    margin: length("--preset-margin"),
    workspaces: { left: middle, right: middle },
    island: holder,
    camera: null,
  };
}

function drawIsland(card: HTMLElement, need: number, props: Props): boolean {
  const { notice, camera } = props;
  const bar = card.parentElement;
  if (!bar?.classList.contains("bar-preset")) return false;
  const space = bar.dataset.length === "islands" ? islandSpace(bar, camera) : floatingSpace(bar, need, props);
  if (!space) return false;
  const shape = islandNotice(notice.style, need, space);
  card.dataset.join = "island";
  card.dataset.edge = space.edge;
  card.style.setProperty("--notice-closed", shape.closed);
  card.style.setProperty("--notice-opened", shape.opened);
  const lengths = {
    "--notice-top": shape.offset, "--notice-h": shape.height, "--notice-body-top": 0,
    "--notice-canvas": shape.width, "--notice-rise": 0, "--notice-x": shape.middle, "--notice-r": shape.radius,
  };
  for (const [name, value] of Object.entries(lengths)) card.style.setProperty(name, `${value}px`);
  return true;
}

function drawJoined(card: HTMLElement, need: number, props: Props) {
  const { middle, within, ...space } = measure(card, props);
  const shape = noticeShape(props.notice.style, need, space);
  card.dataset.join = shape.join;
  if (opensUp(card.parentElement, props.notice.style === "bar")) card.dataset.edge = "bottom";
  else delete card.dataset.edge;
  const rise = shape.join === "hang" ? HANG_OVERLAP : 0;
  const canvas = shape.width + 2 * shape.flare;
  const from = { ...shape.from, width: Math.min(shape.from.width, shape.width) };
  card.style.setProperty("--notice-closed", notchPath(canvas, from, rise));
  card.style.setProperty("--notice-opened", notchPath(canvas, shape, rise));
  const lengths = {
    "--notice-top": shape.top, "--notice-h": shape.height, "--notice-body-top": shape.bodyTop,
    "--notice-canvas": canvas, "--notice-rise": rise,
  };
  for (const [name, value] of Object.entries(lengths)) card.style.setProperty(name, `${value}px`);
  if (middle !== null) {
    const { left, right } = within ?? { left: 0, right: card.parentElement?.clientWidth ?? 0 };
    card.style.setProperty("--notice-x", `${right > left ? left + noticeMiddle(middle - left, canvas, right - left) : middle}px`);
  }
}

function uncover(bar: Element | null) {
  for (const part of bar?.querySelectorAll("[data-covered]") ?? []) part.removeAttribute("data-covered");
}

function coverReadings(card: HTMLElement) {
  const bar = card.parentElement;
  uncover(bar);
  const drawn = [".bar-notice-skin", ".bar-notice-body"].flatMap((part) => card.querySelector(part) ?? []).find((part) => part.getClientRects().length > 0);
  if (!bar || !drawn) return;
  const notice = drawn.getBoundingClientRect();
  for (const reading of bar.querySelectorAll(READINGS)) {
    const widgets = [...reading.children].filter((widget) => widget.getClientRects().length > 0);
    const covered = widgets.filter((widget) => {
      const box = widget.getBoundingClientRect();
      return box.right > notice.left && box.left < notice.right;
    });
    if (!covered.length) continue;
    for (const part of covered.length === widgets.length ? [reading] : covered) part.setAttribute("data-covered", "");
  }
}

export function LayoutNoticeCard(props: Props) {
  const { notice, open, speed, camera } = props;
  const { layout, previous, style, zoneLayoutName } = notice;
  const card = useRef<HTMLDivElement>(null);
  const posed = useRef(false);
  const [bringError, setBringError] = useState<string | null>(null);

  useLayoutEffect(() => {
    const element = card.current;
    if (!element) return;
    if (style === "all") {
      const width = choiceWidth(noticeLayouts(notice).length, element.parentElement?.clientWidth ?? 0);
      element.style.setProperty("--notice-choice", `${width}px`);
      element.toggleAttribute("data-tight", width < ROOMY_CHOICE);
    }
    const need = element.querySelector<HTMLElement>(".bar-notice-body")?.offsetWidth ?? 0;
    if (!drawIsland(element, need, props)) drawJoined(element, need, props);
    if (!posed.current) {
      posed.current = true;
      pose(element, previous);
      void element.offsetWidth;
    }
    pose(element, layout);
    element.toggleAttribute("data-open", open);
    if (props.covers && open && style === "bar") coverReadings(element);
    else uncover(element.parentElement);
  });

  useLayoutEffect(() => {
    const bar = card.current?.parentElement ?? null;
    return () => uncover(bar);
  }, []);

  const timing = noticeTiming(speed);
  const { sent } = notice;
  if (sent) {
    return (
      <div ref={card} className="bar-notice" data-style={style === "all" ? "drop" : style} data-sent
        data-camera={camera.width > 0 || undefined}
        style={{ "--notice-open": `${timing.open}ms`, "--notice-close": `${timing.close}ms` } as CSSProperties}>
        <div className="bar-notice-skin" />
        <div className="bar-notice-body">
          <button type="button" className="bar-notice-name bar-notice-sent"
            aria-label={noticeLabel(notice)} title={`Bring ${sent.app} here`}
            onClick={() => {
              setBringError(null);
              barBringWindow(sent.window).catch((error: unknown) => setBringError(String(error)));
            }}>
            <span className="bar-notice-label"><span>{sent.app}</span><small>went to {sent.workspace}</small></span>
          </button>
          {bringError && <small className="bar-notice-error" role="alert">{bringError}</small>}
        </div>
      </div>
    );
  }
  const label = notice.step ? <span key={notice.step} className="bar-notice-label" data-step>{notice.step}</span> : (
    <span key={layout} className="bar-notice-label">
      {layoutTitle(layout)}
      {style === "drop" && layout === "zones" && zoneLayoutName && <small>{zoneLayoutName}</small>}
    </span>
  );
  const choices = noticeLayouts(notice);
  return (
    <div ref={card} className="bar-notice" role="img" aria-label={noticeLabel(notice)} data-style={style}
      data-camera={camera.width > 0 || undefined}
      style={{ "--notice-open": `${timing.open}ms`, "--notice-close": `${timing.close}ms` } as CSSProperties}>
      <div className="bar-notice-skin" />
      <div className="bar-notice-body" aria-hidden="true">
        {style === "all" ? <>
          <span className="bar-notice-marker" style={{ transform: markerAt(choices.indexOf(layout)) }} />
          {choices.map((choice) => (
            <span key={choice} className="bar-notice-choice" data-current={choice === layout || undefined}>
              <Mini layout={choice} />{layoutTitle(choice)}
            </span>
          ))}
        </> : <>
          <span className="bar-notice-live"><Mini /></span>
          <span className="bar-notice-name">{label}</span>
        </>}
      </div>
    </div>
  );
}
