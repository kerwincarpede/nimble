import type { WorkspaceLayout } from "../../live-workspaces/api";
import type { Platform } from "../../runtime/types";
import { Suspense, lazy, useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { barPanelFit, barPanelPlace, type BarLayout, type BarPanel, type BarPanelId } from "../api";
import { PanelHeader } from "./PanelHeader";
import { PanelTitleContext } from "./titleContext";
import { MOTION_EVENT, PANEL_MOVING, movePanelFromLast, rememberPanel } from "../barMotion";
import { panelTriggerFor } from "../hover";
import { islandOf, nextMeasure, type Island } from "../island";
import type { ThemeId } from "../themes/themes";
import "./panels.css";

export interface PanelHostProps {
  panel: BarPanel;
  displayId: string;
  platform?: Platform;
  layout: BarLayout;
  trigger: HTMLButtonElement | null;
  onSwitch: (name: string) => void;
  focusLayout?: boolean;
  onLayout?: (name: string, layout: WorkspaceLayout | null) => void;
  /** The display's theme, when it has one; the six original themes pass nothing. */
  theme?: ThemeId | null;
  island?: boolean;
  /** The panel opened on hover and shows its short summary, where it has one. */
  peek?: boolean;
}

const keepsFocus = new Set<BarPanelId>(["overview", "volume", "clock", "battery"]);

export function PanelFrame({ panel, layout, trigger: openedBy, title: heading, showHeader, headerEnd, island: grows = false, keepFocus = false, children }: {
  panel: BarPanel;
  layout: BarLayout;
  trigger: HTMLButtonElement | null;
  title: string;
  showHeader?: boolean;
  /** Drawn at the end of the shown header. */
  headerEnd?: ReactNode;
  island?: boolean;
  /** Leaves focus on the reading, as a summary opened on hover or focus does. */
  keepFocus?: boolean;
  children: ReactNode;
}) {
  const [trigger] = useState(openedBy);
  const titleId = useId();
  const element = useRef<HTMLElement>(null);
  const title_ = useRef<HTMLHeadingElement>(null);
  const { id, width, height, inset, lastStart, session } = panel;

  useLayoutEffect(() => {
    const host = element.current;
    const bar = host?.closest(".workspace-bar");
    if (!host || !bar) return;
    const island = islandOf(bar);
    if (island) {
      const rail = layout === "rail-left" || layout === "rail-right";
      let placed: number | null = null;
      const reading = trigger?.isConnected ? trigger : panelTriggerFor(bar, id);
      const place = () => {
        if (island.closingFor(host)) return;
        const length = rail ? host.offsetHeight : width;
        const under = island.startUnder(reading, length);
        if (under === null) return;
        const last = rail ? lastStart + Math.max(0, height - length) : lastStart;
        const start = Math.max(inset, Math.min(last, under));
        if (start !== placed) {
          placed = start;
          host.style.setProperty("--panel-start", `${start}px`);
          void barPanelPlace(session, start).catch(() => {});
        }
        island.present(host, session);
      };
      place();
      const observer = typeof ResizeObserver === "function" ? new ResizeObserver(place) : null;
      observer?.observe(host);
      return () => observer?.disconnect();
    }
    const bounds = bar.getBoundingClientRect();
    const owner = trigger?.closest("[data-panel-owner]") ?? bar.querySelector(".centre-wing") ?? bar;
    const capsule = trigger?.closest(".bar-cap");
    const anchor = (layout === "capsules" || layout === "bottom" ? capsule ?? owner : trigger ?? owner).getBoundingClientRect();
    const rail = layout === "rail-left" || layout === "rail-right";
    const half = layout === "centre-wing" ? trigger?.closest(".centre-wing-half") : null;
    const transform = half ? getComputedStyle(half).transform : "";
    const shift = transform && transform !== "none" ? new DOMMatrixReadOnly(transform).m41 : 0;
    const centre = anchor.left + anchor.width / 2 - bounds.left - shift;
    const offset = rail ? anchor.top - bounds.top : centre - width / 2;
    const start = Math.max(inset, Math.min(lastStart, offset));
    host.style.setProperty("--panel-start", `${start}px`);
    void barPanelPlace(session, start).catch(() => {});
    const pivot = rail ? anchor.top + anchor.height / 2 - bounds.top : centre;
    host.style.setProperty("--panel-pivot", `${Math.max(0, Math.min(rail ? height : width, pivot - start))}px`);
  }, [trigger, layout, width, height, inset, lastStart, session, id]);

  const takesFocus = !grows && !keepFocus && !keepsFocus.has(panel.id);
  useLayoutEffect(() => {
    const host = element.current;
    const island = islandOf(host);
    if (!host || !island) return;
    return () => island.leave(host);
  }, []);

  useLayoutEffect(() => {
    const host = element.current;
    const bar = host?.closest<HTMLElement>(".workspace-bar");
    if (!host || !bar || layout === "rail-left" || layout === "rail-right" || islandOf(bar)) return;
    const style = getComputedStyle(bar);
    const speed = Number.parseFloat(style.getPropertyValue("--motion-speed")) || 1.5;
    movePanelFromLast(host, speed);
    return () => rememberPanel(host);
  }, [layout]);

  useLayoutEffect(() => {
    const host = element.current;
    const running = host && typeof host.getAnimations === "function" ? host.getAnimations() : [];
    if (!host || running.length === 0) return;
    host.classList.add(PANEL_MOVING);
    let settled = false;
    void Promise.allSettled(running.map((animation) => animation.finished)).then(() => {
      if (settled) return;
      host.classList.remove(PANEL_MOVING);
      host.dispatchEvent(new Event(MOTION_EVENT, { bubbles: true }));
    });
    return () => { settled = true; };
  }, []);

  useLayoutEffect(() => {
    if (takesFocus) title_.current?.focus({ preventScroll: true });
  }, [takesFocus]);

  const body = useRef<HTMLDivElement>(null);
  const allotted = useRef(height);
  useLayoutEffect(() => {
    allotted.current = height;
  }, [height]);
  useLayoutEffect(() => {
    const host = element.current;
    const content = body.current;
    if (!host || !content || typeof ResizeObserver !== "function") return;
    const island = islandOf(host);
    let last = 0;
    let settling = false;
    let gone = false;
    const natural = () => {
      const style = getComputedStyle(host);
      const frame = [style.paddingTop, style.paddingBottom, style.borderTopWidth, style.borderBottomWidth]
        .reduce((total, size) => total + (Number.parseFloat(size) || 0), 0);
      return 1 + Math.ceil(content.offsetHeight + frame);
    };
    const send = (height: number) => {
      last = height;
      void barPanelFit(session, height).catch(() => {});
    };
    const fitIsland = (island: Island) => {
      if (island.closingFor(host)) return;
      const wanted = natural();
      if (wanted > allotted.current && wanted !== last) {
        last = wanted;
        void barPanelFit(session, wanted, "grow", nextMeasure()).catch(() => {});
      }
      if (settling) return;
      settling = true;
      void island.settled().then(() => {
        settling = false;
        if (gone || content.offsetHeight <= 0 || island.closingFor(host)) return;
        last = natural();
        void barPanelFit(session, last, "settled", nextMeasure()).catch(() => {});
      });
    };
    const fit = () => {
      if (island) {
        if (content.offsetHeight > 0) fitIsland(island);
        return;
      }
      const moving = (typeof host.getAnimations === "function" ? host.getAnimations() : []).filter((animation) => animation.playState === "running" || animation.pending);
      if (moving.length > 0) {
        void Promise.allSettled(moving.map((animation) => animation.finished)).then(fit);
        return;
      }
      if (content.offsetHeight <= 0) return;
      const wanted = natural();
      if (wanted !== last) send(wanted);
    };
    const observer = new ResizeObserver(fit);
    observer.observe(content);
    fit();
    return () => {
      gone = true;
      observer.disconnect();
    };
  }, [session]);

  const title = { id: titleId, ref: title_, focusable: takesFocus || grows, autoFocus: !grows };
  return (
    <section ref={element} className="bar-panel" role="dialog" aria-labelledby={titleId} data-panel={panel.id} style={{ width, maxHeight: height }}>
      <PanelTitleContext value={title}>
        <div ref={body} className="bar-panel-body">
          {showHeader && <PanelHeader title={heading}>{headerEnd}</PanelHeader>}
          {children}
        </div>
      </PanelTitleContext>
    </section>
  );
}

const OverviewPanel = lazy(() => import("./Overview").then(({ Overview, LayoutKey }) => ({
  default: ({ panel, displayId, platform, layout, trigger, onSwitch, onLayout, focusLayout, theme, island }: PanelHostProps) => (
    <PanelFrame panel={panel} layout={layout} trigger={trigger} island={island} title="Workspaces overview" showHeader
      headerEnd={theme && <LayoutKey chord={panel.overview?.layoutChord ?? null} platform={platform ?? "macos"} />}>
      <Overview data={panel.overview} displayId={displayId} platform={platform} onSwitch={onSwitch} onLayout={onLayout} focusLayout={focusLayout} />
    </PanelFrame>
  ),
})));

const SystemDetailPanel = lazy(() => import("../system/SystemPanel").then(({ CpuPanel, MemoryPanel }) => ({
  default: ({ panel, layout, trigger, island }: PanelHostProps) => (
    <PanelFrame panel={panel} layout={layout} trigger={trigger} island={island} title={panel.id === "cpu" ? "CPU" : "Memory"}>
      {panel.id === "cpu" ? <CpuPanel /> : <MemoryPanel />}
    </PanelFrame>
  ),
})));

const AiUsageDetailPanel = lazy(() => import("../ai-usage/AiUsagePanel").then(({ AiUsagePanel }) => ({
  default: ({ panel, layout, trigger, island }: PanelHostProps) => (
    <PanelFrame panel={panel} layout={layout} trigger={trigger} island={island} title="AI usage">
      <AiUsagePanel />
    </PanelFrame>
  ),
})));

const DeviceDetailPanel = lazy(() => import("../device/DevicePanel").then(({ BatteryPanel, ClockPanel, VolumePanel }) => ({
  default: ({ panel, layout, trigger, island }: PanelHostProps) => (
    <PanelFrame panel={panel} layout={layout} trigger={trigger} island={island}
      title={panel.id === "battery" ? "Battery" : panel.id === "volume" ? "Sound" : "Clock"}>
      {panel.id === "battery" ? <BatteryPanel /> : panel.id === "volume" ? <VolumePanel /> : <ClockPanel />}
    </PanelFrame>
  ),
})));

const NetworkDetailPanel = lazy(() => import("../network/NetworkPanel").then(({ NetworkPanel }) => ({
  default: ({ panel, layout, trigger, island }: PanelHostProps) => (
    <PanelFrame panel={panel} layout={layout} trigger={trigger} island={island} title="Network">
      <NetworkPanel />
    </PanelFrame>
  ),
})));

const BluetoothDetailPanel = lazy(() => import("../bluetooth/BluetoothPanel").then(({ BluetoothPanel }) => ({
  default: ({ panel, layout, trigger, island }: PanelHostProps) => (
    <PanelFrame panel={panel} layout={layout} trigger={trigger} island={island} title="Bluetooth">
      <BluetoothPanel />
    </PanelFrame>
  ),
})));

const TeamsDetailPanel = lazy(() => import("../teams/TeamsPanel").then(({ TeamsPanel }) => ({
  default: ({ panel, layout, trigger, island }: PanelHostProps) => (
    <PanelFrame panel={panel} layout={layout} trigger={trigger} island={island} title="Teams">
      <TeamsPanel />
    </PanelFrame>
  ),
})));

/** Astra's hover summary card is 320 px wide, narrower than the panel; github-panel.css trims the frame padding to its 13 px. */
const GITHUB_SUMMARY_WIDTH = 320;

const GithubDetailPanel = lazy(() => import("../github/GithubPanel").then(({ GithubPanel, GithubSummary }) => ({
  default: ({ panel, layout, trigger, island, peek }: PanelHostProps) => (
    <PanelFrame panel={peek ? { ...panel, width: Math.min(panel.width, GITHUB_SUMMARY_WIDTH) } : panel} layout={layout} trigger={trigger} island={island} keepFocus={peek} title="GitHub">
      {peek ? <GithubSummary /> : <GithubPanel />}
    </PanelFrame>
  ),
})));

export function PanelHost(props: PanelHostProps) {
  const { id } = props.panel;
  const content = id === "overview" ? <OverviewPanel {...props} />
    : id === "cpu" || id === "memory" ? <SystemDetailPanel {...props} />
    : id === "aiUsage" ? <AiUsageDetailPanel {...props} />
    : id === "network" ? <NetworkDetailPanel {...props} />
    : id === "bluetooth" ? <BluetoothDetailPanel {...props} />
    : id === "teams" ? <TeamsDetailPanel {...props} />
    : id === "github" ? <GithubDetailPanel {...props} />
    : <DeviceDetailPanel {...props} />;
  return <Suspense fallback={null}>{content}</Suspense>;
}

export default PanelHost;
