import { useEffect, useRef, type RefObject } from "react";
import { barTooltips, type BarTooltip, type BarTooltipSide } from "./api";

const NAMED = [".bar-workspace", ".bar-front-app", ".bar-status", ".bar-error", ".bar-device-cup"].map((name) => `${name}[title]`).join(", ");
const SIZED = ".bar-cap, .bar-workspace, .bar-front-app, .bar-status, .bar-error";
export const TOOLTIP_SETTLE_MS = 1000;

export function namedParts(root: HTMLElement): BarTooltip[] {
  return Array.from(root.querySelectorAll<HTMLElement>(NAMED)).flatMap((element) => {
    if (element.closest("[inert]")) return [];
    const { x, y, width, height } = element.getBoundingClientRect();
    return width < 1 || height < 1 ? [] : [{ x, y, width, height, text: element.title }];
  });
}

export function useNativeTooltips(root: RefObject<HTMLElement | null>, enabled: boolean) {
  const sent = useRef("[]");

  useEffect(() => {
    const element = root.current;
    const send = (tooltips: BarTooltip[]) => {
      const side = (element?.dataset.side ?? "top") as BarTooltipSide;
      const next = tooltips.length > 0 ? JSON.stringify([side, tooltips]) : "[]";
      if (next === sent.current) return;
      sent.current = next;
      void barTooltips(tooltips, side).catch(() => {});
    };
    if (!enabled || !element) {
      send([]);
      return;
    }
    let timer = 0;
    const settle = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => send(namedParts(element)), TOOLTIP_SETTLE_MS);
    };
    const resize = typeof ResizeObserver === "function" ? new ResizeObserver(settle) : null;
    for (const part of element.querySelectorAll(SIZED)) resize?.observe(part);
    window.addEventListener("resize", settle);
    settle();
    return () => {
      window.clearTimeout(timer);
      resize?.disconnect();
      window.removeEventListener("resize", settle);
    };
  });
}
