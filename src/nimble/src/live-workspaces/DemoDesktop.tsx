import { DEMO_NAMES, type DemoKind, type DemoWindow } from "./demo";

const SNAPS: Record<string, string> = {
  "snap left": "0 50% 0 0", "snap right": "0 0 0 50%", "snap top": "0 0 50% 0", "snap bottom": "50% 0 0 0",
  "snap top-left": "0 50% 50% 0", "snap top-right": "0 0 50% 50%", "snap bottom-left": "50% 50% 0 0", "snap bottom-right": "50% 0 0 50%",
  "snap left-third": "0 66.6% 0 0", "snap middle-third": "0 33.3% 0 33.3%", "snap right-third": "0 0 0 66.6%",
  "snap left-two-thirds": "0 33.3% 0 0", "snap right-two-thirds": "0 0 0 33.3%",
  "snap maximise": "0", "snap centre": "16% 20%", "snap shrink": "22% 26%", "snap grow": "10% 14%", "snap restore": "8% 34% 22% 4%",
};

const LINES: Record<DemoWindow, number[]> = { notes: [92, 78, 85, 60], terminal: [55, 72, 40], messages: [64, 48, 70] };

export default function DemoDesktop({ kind, order, focused, workspaces, workspace = 0, snap = "snap restore" }: {
  kind: DemoKind;
  order: DemoWindow[];
  focused: DemoWindow;
  workspaces: string[];
  workspace?: number;
  snap?: string;
}) {
  const shown = kind === "snap" ? order.filter((name) => name === focused) : order;
  const at = order.indexOf(focused);
  return (
    <div className="demo-desktop" aria-hidden="true">
      <div className="demo-bar">
        <i />
        {workspaces.slice(0, 9).map((name, index) => <b key={index} className={index === workspace ? "active" : undefined}>{name.slice(0, 8) || index + 1}</b>)}
        <span>9:41</span>
      </div>
      <div className={`demo-windows ${kind}`}>
        {shown.map((name, index) => (
          <div key={name} className={`demo-window ${name}${name === focused ? " focus" : ""}`}
            style={kind === "snap" ? { inset: SNAPS[snap] ?? SNAPS["snap restore"] } : kind === "scrolling" ? { gridColumn: ((index - at + 4) % 3) + 1 } : undefined}>
            <div className="demo-title"><i />{DEMO_NAMES[name]}</div>
            <div className="demo-lines">{LINES[name].map((width, line) => <span key={line} style={{ width: `${width}%` }} />)}</div>
          </div>
        ))}
      </div>
    </div>
  );
}
