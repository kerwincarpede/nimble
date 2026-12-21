import type { CSSProperties } from "react";
import { DEMO_NAMES, DEMO_PAGES, type DemoKind, type DemoWindow } from "./demo";

const SNAPS: Record<string, string> = {
  "snap left": "0 50% 0 0", "snap right": "0 0 0 50%", "snap top": "0 0 50% 0", "snap bottom": "50% 0 0 0",
  "snap top-left": "0 50% 50% 0", "snap top-right": "0 0 50% 50%", "snap bottom-left": "50% 50% 0 0", "snap bottom-right": "50% 0 0 50%",
  "snap left-third": "0 66.6% 0 0", "snap middle-third": "0 33.3% 0 33.3%", "snap right-third": "0 0 0 66.6%",
  "snap left-two-thirds": "0 33.3% 0 0", "snap right-two-thirds": "0 0 0 33.3%",
  "snap maximise": "0", "snap centre": "16% 20%", "snap shrink": "22% 26%", "snap grow": "10% 14%", "snap restore": "8% 34% 22% 4%",
};

function Lines({ widths }: { widths: number[] }) {
  return widths.map((width, index) => <span key={index} className="demo-line" style={{ width: `${width}%` }} />);
}

function Notes({ workspace }: { workspace: number }) {
  return (
    <div className="demo-doc">
      <strong>{DEMO_PAGES[workspace % DEMO_PAGES.length]}</strong>
      <svg viewBox="0 0 160 72">
        <rect className="demo-sky" width="160" height="72" />
        <circle className="demo-sun" cx="120" cy="24" r="12" />
        <path className="demo-far" d="M0 48 40 17l45 33 34-16 41 14v24H0" />
        <path className="demo-near" d="m0 55 18-9 44 10 38-25 60 33v8H0" />
        <path className="demo-front" d="M0 69q68-27 98-9 22-12 62-9v21H0" />
      </svg>
      <b>Day {workspace + 1}</b>
      <Lines widths={[97, 85, 90, 52]} /><br /><Lines widths={[84, 97, 64]} />
    </div>
  );
}

function Terminal() {
  return (
    <div className="demo-code">
      <p><b>❯</b> <em>cd</em> field-notes</p>
      <p><b>❯</b> <em>git</em> status</p>
      <p>On branch main</p>
      <p><b>❯</b> ▋</p>
    </div>
  );
}

function Messages() {
  return [65, 40].map((width) => <div key={width} className="demo-chat"><i /><div><Lines widths={[width, 93]} /></div></div>);
}

export default function DemoDesktop({ kind, order, focused, workspaces, labels, workspace = 0, snap = "snap left" }: {
  kind: DemoKind;
  order: DemoWindow[];
  focused: DemoWindow;
  workspaces: string[];
  labels?: string[];
  workspace?: number;
  snap?: string;
}) {
  const shown = kind === "snap" ? order.filter((name) => name === focused) : order;
  const at = order.indexOf(focused);
  return (
    <div className="demo-desktop" aria-hidden="true">
      <svg className="demo-wall" style={{ "--turn": `${workspace * 38}deg` } as CSSProperties} viewBox="0 0 400 256" preserveAspectRatio="none">
        <path className="demo-hill-a" d="M0 0h400v30Q147 42 0 177Z" />
        <path className="demo-hill-b" d="M0 256Q100 90 400 67v190" />
        <path className="demo-hill-c" d="M0 256q280-44 400-176v180" />
      </svg>
      <div className="demo-bar">
        <span>▥</span>
        {workspaces.slice(0, 9).map((_, index) => <b key={index} className={index === workspace ? "active" : undefined}>{labels?.[index] ?? index + 1}</b>)}
        <span className="demo-clock">▴ ▰ 9:41</span>
      </div>
      <div className={`demo-windows ${kind}`}>
        {shown.map((name, index) => (
          <div key={name} className={`demo-window ${name}${name === focused ? " focus" : ""}`}
            style={kind === "snap" ? { inset: SNAPS[snap] ?? SNAPS["snap left"] } : kind === "scrolling" ? { gridColumn: ((index - at + 4) % 3) + 1 } : undefined}>
            <div className="demo-title">{DEMO_NAMES[name]}</div>
            {name === "notes" ? <Notes workspace={workspace} /> : name === "terminal" ? <Terminal /> : <Messages />}
          </div>
        ))}
      </div>
    </div>
  );
}
