import { useContext, useEffect, useId, useState, type CSSProperties } from "react";
import { decimal } from "../../app/format";
import { useHost } from "../../app/platform";
import { initials, tileTone } from "../../workspace/apps";
import { PanelHeader } from "../panels/PanelHeader";
import { PanelHero } from "../panels/PanelHero";
import { openActivityMonitor, type SystemBusyApp, type SystemCoreCount, type SystemMemoryApp, type SystemPressure, type SystemReading } from "./api";
import { cpuHistoryPlot } from "./history";
import { HistoryChart } from "./HistoryChart";
import { SystemPanelReading } from "../readings";
import { CPU_ICON, MEMORY_ICON } from "./systemIcons";
import "./system-panel.css";

const BLANK = "\u00a0";

function loadLevel(percent: number): SystemPressure {
  return percent >= 90 ? "critical" : percent >= 70 ? "warning" : "normal";
}

const alertLevel: Record<SystemPressure, "warn" | "bad" | undefined> = { normal: undefined, warning: "warn", critical: "bad" };

const loadLabel: Record<SystemPressure, string> = {
  normal: "Normal load",
  warning: "High load",
  critical: "Very high load",
};

const coreLabel: Record<SystemCoreCount["kind"], string> = { super: "Super", performance: "Performance", efficiency: "Efficiency" };

function coreGroups(counts: SystemCoreCount[], load: (number | null)[]) {
  let first = 0;
  return counts.map(({ kind, count }) => {
    const group = { key: kind, label: coreLabel[kind], load: load.slice(first, first + count), first };
    first += count;
    return group;
  });
}

function CpuCard({ reading }: { reading: SystemReading | null }) {
  const isMac = useHost().platform === "macos";
  const waiting = !reading?.detail;
  const history = reading?.cpuHistory ?? [];
  const plot = cpuHistoryPlot(history, 100);
  const percent = reading?.cpuPercent ?? null;
  const coreLoad = reading?.detail?.coreLoad ?? [];
  const coreCounts = reading?.detail?.coreCounts;
  const cores = coreLoad.length || (coreCounts ?? []).reduce((total, { count }) => total + count, 0);
  const groups = coreCounts ? coreGroups(coreCounts, coreLoad) : [{ key: "cores", label: null, load: coreLoad, first: 0 }];
  return (
    <section className="bar-system-card" aria-label="CPU" data-level={percent === null ? undefined : alertLevel[loadLevel(percent)]}>
      <PanelHeader title="CPU" subtitle="Last minute, every 2 s">
        {percent !== null && <span className="bar-chip bar-system-pressure" data-level={loadLevel(percent)}>{loadLabel[loadLevel(percent)]}</span>}
      </PanelHeader>
      <PanelHero percent={percent} icon={CPU_ICON}>
        <strong>{percent === null ? "—" : <>{percent}<small>%</small></>}</strong>
        <span>
          {cores > 0 ? `${cores} ${cores === 1 ? "core" : "cores"}` : waiting ? BLANK : "Per-core load"}
          {isMac && waiting && <><br />{BLANK}</>}
          {coreCounts && <><br />{coreCounts.map(({ kind, count }) => `${count} ${kind}`).join(" · ")}</>}
        </span>
      </PanelHero>
      <HistoryChart label="CPU use over the last minute" samples={history} scale={["100%", "50%"]}
        describe={(value) => `${value}%`} marks caption={plot ? `average ${plot.average}%` : undefined} />
      {coreLoad.length === 0 ? (
        <div className="bar-system-cores" data-waiting aria-hidden="true">
          <div className="bar-system-core-group">
            <div className="bar-system-core-bars"><span className="bar-system-core" /></div>
            {isMac && <span className="bar-panel-caps bar-system-core-label">Performance</span>}
          </div>
        </div>
      ) : (
        <div className="bar-system-cores" role="group" aria-label="Load by core">
          {groups.filter((group) => group.load.length > 0).map((group) => (
            <div key={group.key} className="bar-system-core-group" data-kind={group.key} style={{ flexGrow: group.load.length }}>
              <div className="bar-system-core-bars">
                {group.load.map((load, index) => {
                  const label = `Core ${group.first + index + 1}: ${load === null ? "unavailable" : `${load}%`}`;
                  return (
                    <span key={index} role="img" aria-label={label} title={label} className="bar-system-core" data-hot={(load ?? 0) > 60 || undefined}>
                      <span style={{ height: `${load ?? 0}%`, "--v": load ?? 0 } as CSSProperties} />
                    </span>
                  );
                })}
              </div>
              {group.label && <span className="bar-panel-caps bar-system-core-label">{group.label}</span>}
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

const BYTES_PER_GB = 1024 ** 3;
const gb = (value: number) => value.toLocaleString(undefined, { maximumFractionDigits: 1 });

const pressureLabel: Record<SystemPressure, string> = {
  normal: "Normal pressure",
  warning: "Pressure warning",
  critical: "Critical pressure",
};

const memoryParts = [
  { key: "appsBytes", label: "Apps", tone: "apps" },
  { key: "wiredBytes", label: "Wired", tone: "wired" },
  { key: "compressedBytes", label: "Compressed", tone: "compressed" },
  { key: "cachedBytes", label: "Cached files", tone: "cached" },
] as const;

function MemoryCard({ reading }: { reading: SystemReading | null }) {
  const { platform } = useHost();
  const isMac = platform === "macos";
  const waiting = !reading?.detail;
  const memory = reading?.memory;
  const breakdown = reading?.detail?.memory;
  const pressure = reading?.detail?.pressure;
  const swap = reading?.detail?.swap;
  const swapLabel = platform === "windows" ? "Page file" : "Swap";
  const showPressure = isMac || Boolean(pressure);
  const showSwap = isMac || waiting || Boolean(swap);
  const missing = waiting ? BLANK : "—";
  const showBreakdown = isMac || Boolean(breakdown);
  const used = memory && memory.totalBytes > 0 ? Math.max(0, Math.min(100, 100 * memory.usedBytes / memory.totalBytes)) : 0;
  const showTrack = showBreakdown || waiting || Boolean(memory);
  return (
    <section className="bar-system-card" aria-label="Memory" data-level={pressure ? alertLevel[pressure] : undefined}>
      <PanelHeader title="Memory" subtitle="Used out of installed">
        {showPressure && (
          <span className="bar-chip bar-system-pressure" data-level={pressure ?? undefined} data-waiting={waiting || undefined} aria-hidden={waiting || undefined}>
            {pressure ? pressureLabel[pressure] : waiting ? pressureLabel.normal : "Pressure unavailable"}
          </span>
        )}
      </PanelHeader>
      <PanelHero percent={memory ? used : null} icon={MEMORY_ICON}>
        <strong>{memory ? <>{decimal(memory.usedBytes / BYTES_PER_GB, 1)}<small>GB</small></> : missing}</strong>
        <span>
          {memory ? `of ${gb(memory.totalBytes / BYTES_PER_GB)} GB` : waiting ? "Measuring memory…" : "Installed memory unavailable"}
          {showSwap && (
            <>
              <br />
              {waiting ? BLANK : <><span className="bar-system-swap-line">{swapLabel}</span>{" "}
              <span className="bar-system-swap-value">{swap ? `${decimal(swap.usedBytes / BYTES_PER_GB, 1)} of ${gb(swap.totalBytes / BYTES_PER_GB)} GB` : "—"}</span></>}
            </>
          )}
        </span>
      </PanelHero>
      {showTrack && (
        <div className="bar-system-memory-track" aria-hidden="true">
          {memory && breakdown && memoryParts.map(({ key, tone }) => (
            <span key={key} data-part={tone} style={{ width: `${100 * breakdown[key] / memory.totalBytes}%`, "--v": 100 * breakdown[key] / memory.totalBytes } as CSSProperties} />
          ))}
          {!isMac && memory && !breakdown && (
            <span data-part="apps" style={{ width: `${used}%`, "--v": used } as CSSProperties} />
          )}
        </div>
      )}
      {showBreakdown && (
        <dl className="bar-system-memory-details">
          {memoryParts.map(({ key, label, tone }) => (
            <div key={key}>
              <dt data-part={tone}>{label}</dt>
              <dd>{breakdown ? `${decimal(breakdown[key] / BYTES_PER_GB, 1)} GB` : missing}</dd>
            </div>
          ))}
        </dl>
      )}
      <HistoryChart label="Memory use over the last minute" samples={reading?.memoryHistory ?? []} variant="memory" marks
        scale={[memory ? `${gb(memory.totalBytes / BYTES_PER_GB)} GB` : "100%"]}
        describe={(value) => memory ? `${decimal(value / 100 * memory.totalBytes / BYTES_PER_GB, 1)} GB` : `${value}%`} />
    </section>
  );
}

function AppRank({ pid, name, index, share, value }: { pid: number; name: string; index: number; share: number; value: string }) {
  return (
    <li key={pid}>
      <span className="bar-app-rank">{index + 1}</span>
      <span className={`bar-app-tile bar-system-app-tile t${tileTone(name)}`} aria-hidden="true">{initials(name)}</span>
      <span className="bar-app-name" title={name}>{name}</span>
      <span className="bar-app-track" aria-hidden="true">
        <span style={{ width: `${Math.max(0, Math.min(100, share))}%`, "--i": index, "--v": Math.max(0, Math.min(100, share)) } as CSSProperties} />
      </span>
      <span className="bar-app-load">{value}</span>
    </li>
  );
}

const TOP = 10;
const lastShown = { cpu: TOP, memory: TOP };

function useLastShown(kind: keyof typeof lastShown, count: number) {
  useEffect(() => {
    if (count) lastShown[kind] = count;
  }, [kind, count]);
  return lastShown[kind];
}

function MeasuringApps({ rows, children }: { rows: number; children: string }) {
  return (
    <div className="bar-system-measuring">
      <p className="bar-panel-list-empty">{children}</p>
      <ol className="bar-app-list" aria-hidden="true">
        {Array.from({ length: rows }, (_, index) => <AppRank key={index} pid={index} name={BLANK} index={index} share={0} value={BLANK} />)}
      </ol>
    </div>
  );
}

function BusiestApps({ apps }: { apps: SystemBusyApp[] | null }) {
  const heading = useId();
  const shown = apps?.slice(0, TOP) ?? [];
  const most = Math.max(1, ...shown.map((app) => app.cpuTenths));
  const rows = useLastShown("cpu", shown.length);
  return (
    <section className="bar-system-busiest" aria-labelledby={heading}>
      <h3 id={heading} className="bar-panel-caps">Top apps by CPU</h3>
      {shown.length ? (
        <ol className="bar-app-list" role="list">
          {shown.map(({ pid, name, cpuTenths }, index) => (
            <AppRank key={pid} pid={pid} name={name} index={index} share={100 * cpuTenths / most} value={`${decimal(cpuTenths / 10, 1)}%`} />
          ))}
        </ol>
      ) : apps === null ? <MeasuringApps rows={rows}>Measuring app CPU use…</MeasuringApps>
        : <p className="bar-panel-list-empty">No active apps</p>}
    </section>
  );
}

function SystemMonitorFooter({ monitor, waiting }: { monitor: string | null | undefined; waiting: boolean }) {
  const { platform } = useHost();
  const [launchFailed, setLaunchFailed] = useState(false);
  const name = platform === "macos"
    ? "Activity Monitor"
    : platform === "windows"
      ? (monitor ?? "Task Manager")
      : (monitor ?? null);
  if (!name) return waiting ? <footer className="bar-system-footer" data-waiting aria-hidden="true"><button type="button" tabIndex={-1}>{BLANK}</button></footer> : null;
  const launch = () => {
    setLaunchFailed(false);
    void openActivityMonitor().catch(() => setLaunchFailed(true));
  };
  return (
    <footer className="bar-system-footer">
      {launchFailed && <span role="alert">Couldn't open {name}.</span>}
      <button type="button" onClick={launch}>Open {name} <span aria-hidden="true">↗</span></button>
    </footer>
  );
}

export function CpuPanel() {
  const reading = useContext(SystemPanelReading);
  return (
    <>
      <CpuCard reading={reading} />
      <BusiestApps apps={reading?.detail?.busiestApps ?? null} />
      <SystemMonitorFooter monitor={reading?.detail?.systemMonitor} waiting={!reading?.detail} />
    </>
  );
}

function LargestApps({ apps, totalBytes }: { apps: SystemMemoryApp[] | null; totalBytes: number | null }) {
  const heading = useId();
  const shown = apps?.slice(0, TOP) ?? [];
  const most = Math.max(1, ...shown.map((app) => app.bytes));
  const rows = useLastShown("memory", shown.length);
  return (
    <section className="bar-system-busiest" aria-labelledby={heading}>
      <h3 id={heading} className="bar-panel-caps">Top apps by memory</h3>
      {shown.length ? (
        <ol className="bar-app-list" role="list">
          {shown.map(({ pid, name, bytes }, index) => (
            <AppRank key={pid} pid={pid} name={name} index={index} share={totalBytes ? 100 * bytes / most : 0} value={`${decimal(bytes / BYTES_PER_GB, 1)} GB`} />
          ))}
        </ol>
      ) : apps === null ? <MeasuringApps rows={rows}>Measuring app memory…</MeasuringApps>
        : <p className="bar-panel-list-empty">No apps using memory</p>}
    </section>
  );
}

export function MemoryPanel() {
  const reading = useContext(SystemPanelReading);
  return (
    <>
      <MemoryCard reading={reading} />
      <LargestApps apps={reading?.detail?.largestApps ?? null} totalBytes={reading?.memory?.totalBytes ?? null} />
      <SystemMonitorFooter monitor={reading?.detail?.systemMonitor} waiting={!reading?.detail} />
    </>
  );
}
