import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { useReducedMotion } from "../app/motion";
import "./dropzone.css";

import { DROPZONE_STATE_EVENT, dropzoneState, type DropZoneState, type ZonePreview } from "./api";
export { DROPZONE_STATE_EVENT } from "./api";

function ZoneTargets({ preview, surface, radius }: { preview: ZonePreview; surface: string; radius?: number }) {
  const { zones, selected, switchesLayout, workspace, layout } = preview;
  const left = Math.min(...zones.map(({ rect }) => rect.x));
  const right = Math.max(...zones.map(({ rect }) => rect.x + rect.width));
  const top = Math.min(...zones.map(({ rect }) => rect.y));
  return (
    <div className={surface}>
      {zones.map(({ rect, number, occupants }, index) => (
        <div key={number} className="dz-target" data-active={index === selected}
          style={{ left: rect.x, top: rect.y, width: rect.width, height: rect.height, borderRadius: radius }}>
          <span className="dz-target-label">{index === selected
            ? occupants === 0 ? `Place in zone ${number}` : `Stack in zone ${number} · ${occupants} ${occupants === 1 ? "window" : "windows"}`
            : number}</span>
        </div>
      ))}
      <div className="dz-layout" style={{ left: (left + right) / 2, top: top + 12 }}>
        <strong>{workspace ? `${workspace} · ${layout}` : layout}</strong>
        {switchesLayout && <span>{selected === null ? "Drag over a zone to switch layouts" : "Drop to switch to Zones"}</span>}
      </div>
    </div>
  );
}

function ownLabel(): string | null {
  return new URLSearchParams(window.location.search).get("label");
}

export default function DropZoneWindow() {
  const [state, setState] = useState<DropZoneState | null>(null);
  const still = useReducedMotion();

  useEffect(() => {
    document.documentElement.classList.add("dropzone-window");
    return () => document.documentElement.classList.remove("dropzone-window");
  }, []);

  useEffect(() => {
    const label = ownLabel();
    let live = false;
    const stop = listen<DropZoneState>(DROPZONE_STATE_EVENT, (event) => {
      if (label && event.payload.label && event.payload.label !== label) return;
      live = true;
      setState(event.payload);
    });
    dropzoneState(label ?? "")
      .then((current) => {
        if (!live) setState(current);
      })
      .catch(() => {});
    return () => {
      void stop.then((unlisten) => unlisten()).catch(() => {});
    };
  }, []);

  const surface = state?.solid ? "dz-surface dz-solid" : "dz-surface";
  if (state?.zones?.zones.length) return <ZoneTargets preview={state.zones} surface={surface} radius={state.radius} />;
  const rect = state?.rect;
  if (!rect) return <div className={surface} />;
  return (
    <div className={surface} data-testid="dropzone-surface">
      <div
        key={`${rect.x},${rect.y},${rect.width},${rect.height}`}
        data-testid="dropzone"
        data-kind={state.swap ? "swap" : "insert"}
        className={still ? "dz-zone dz-still" : "dz-zone"}
        style={{ left: rect.x, top: rect.y, width: rect.width, height: rect.height, borderRadius: state.radius }}
      >
        <span className="dz-target-label">{state.swap ? "Swap windows" : "Insert window"}</span>
      </div>
    </div>
  );
}
