import { useLayoutEffect, useRef, useState, type CSSProperties } from "react";
import type { WorkspaceLayout } from "../../live-workspaces/api";
import { layoutTitle } from "../../live-workspaces/zones/settings";
import { barBringWindow, type LayoutNotice } from "../api";
import { notchPath } from "../notchPath";
import { islandNotice, type IslandNoticeSpace, type IslandSpan } from "./islandNotice";
import { markerAt, miniClip, noticeGrid, noticeLayouts, noticeMiddle, noticeShape, noticeTiming, type NoticeSpace } from "./layoutNotice";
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
}

const HANG_OVERLAP = 1;
const SLEEVE_EDGE = 4;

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

function measure(card: HTMLElement, { camera, blackCentre, corner, flare, fullBar, notice }: Props): NoticeSpace & { middle: number | null } {
  const bar = card.parentElement;
  const box = bar?.getBoundingClientRect();
  const centre = bar?.querySelector(":scope > .bar-centre");
  const space = { cameraWidth: camera.width, cameraHeight: camera.height, black: blackCentre, corner, flare };
  const themed = bar?.classList.contains("bar-preset") ? bar : null;
  if (box && themed && !camera.width) return underThemedBar(themed, box, space);
  if (box && themed && notice.style === "bar") return besideCamera(themed, box, space);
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

function underThemedBar(bar: Element, box: DOMRect, space: Omit<NoticeSpace, "centre">): NoticeSpace & { middle: number | null } {
  const surface = bar.querySelector(".bar-preset-surface, .bar-preset-island")?.getBoundingClientRect();
  const numbers = bar.querySelector(".bar-preset-workspaces")?.getBoundingClientRect();
  return {
    ...space,
    black: true,
    centre: { width: box.width, bottom: (surface?.bottom ?? box.bottom) - box.top, numbers: numbers?.width ?? 0 },
    middle: numbers ? numbers.left + numbers.width / 2 - box.left : null,
  };
}

function besideCamera(bar: Element, box: DOMRect, space: Omit<NoticeSpace, "centre">): NoticeSpace & { middle: number | null } {
  const middle = box.width / 2;
  const halves = [...bar.querySelectorAll(".bar-preset-workspaces, .bar-theme-sleeve .bar-workspace-row")].map((half) => half.getBoundingClientRect());
  const reach = Math.max(0, ...halves.flatMap(({ left, right }) => [middle - (left - box.left), right - box.left - middle]));
  const width = 2 * (reach + SLEEVE_EDGE);
  return { ...space, centre: { width, bottom: space.cameraHeight, numbers: width }, middle: null };
}

function around(elements: Element[], origin: number): IslandSpan | null {
  const boxes = elements.map((element) => element.getBoundingClientRect());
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
  const offset = Number.parseFloat(getComputedStyle(bar).getPropertyValue("--bar-camera-offset")) || 0;
  return {
    bar: { width: box.width, height: box.height },
    edge,
    inset: edge === "top" ? { near: top - box.top, far: bottom - box.top } : { near: box.bottom - bottom, far: box.bottom - top },
    margin: Math.max(0, Math.min(island.left, box.width - island.right)),
    workspaces,
    island,
    camera: camera.width ? { middle: box.width / 2 + offset, width: camera.width } : null,
  };
}

function drawIsland(card: HTMLElement, need: number, { notice, camera }: Props): boolean {
  const bar = card.parentElement;
  if (bar?.dataset.length !== "islands") return false;
  const space = islandSpace(bar, camera);
  if (!space) return false;
  const shape = islandNotice(notice.style, need, space, noticeGrid(noticeLayouts(notice).length).rows);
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
  const { middle, ...space } = measure(card, props);
  const shape = noticeShape(props.notice.style, need, space, noticeGrid(noticeLayouts(props.notice).length).rows);
  card.dataset.join = shape.join;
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
    const room = card.parentElement?.clientWidth ?? 0;
    card.style.setProperty("--notice-x", `${room ? noticeMiddle(middle, canvas, room) : middle}px`);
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
    const need = element.querySelector<HTMLElement>(".bar-notice-body")?.offsetWidth ?? 0;
    if (!drawIsland(element, need, props)) drawJoined(element, need, props);
    if (!posed.current) {
      posed.current = true;
      pose(element, previous);
      void element.offsetWidth;
    }
    pose(element, layout);
    element.toggleAttribute("data-open", open);
  });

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
            <span className="bar-notice-label">{sent.app}<small>went to {sent.workspace}</small></span>
          </button>
          {bringError && <small className="bar-notice-error" role="alert">{bringError}</small>}
        </div>
      </div>
    );
  }
  const label = notice.step ? <span key={notice.step} className="bar-notice-label">{notice.step}</span> : (
    <span key={layout} className="bar-notice-label">
      {layoutTitle(layout)}
      {style === "drop" && layout === "zones" && zoneLayoutName && <small>{zoneLayoutName}</small>}
    </span>
  );
  const choices = noticeLayouts(notice);
  const { columns } = noticeGrid(choices.length);
  return (
    <div ref={card} className="bar-notice" role="img" aria-label={noticeLabel(notice)} data-style={style}
      data-camera={camera.width > 0 || undefined}
      style={{ "--notice-open": `${timing.open}ms`, "--notice-close": `${timing.close}ms` } as CSSProperties}>
      <div className="bar-notice-skin" />
      <div className="bar-notice-body" aria-hidden="true" style={{ "--notice-columns": columns } as CSSProperties}>
        {style === "all" && !notice.step ? <>
          <span className="bar-notice-marker" style={{ transform: markerAt(choices.indexOf(layout), columns) }} />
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
