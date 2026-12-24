import type { ReactNode } from "react";
import type { WorkspaceSlot } from "./workspaces";
import { workspaceGlyph, type WorkspaceGlyphName } from "./workspaceGlyphs";

export type SlotFace = "number" | "name" | "glyph" | "station";

const PICTURES: Record<WorkspaceGlyphName, ReactNode> = {
  code: <path d="M8.5 7.5 4 12l4.5 4.5M15.5 7.5 20 12l-4.5 4.5" />,
  terminal: <path d="m5 7.5 4 4.5-4 4.5M12 17h7" />,
  web: <><circle cx="12" cy="12" r="8" /><path d="M4 12h16M12 4c2.7 2.4 2.7 13.6 0 16M12 4c-2.7 2.4-2.7 13.6 0 16" /></>,
  chat: <path d="M5 6.5h14A1.5 1.5 0 0 1 20.5 8v7.5A1.5 1.5 0 0 1 19 17h-8l-4.5 3.5V17H5a1.5 1.5 0 0 1-1.5-1.5V8A1.5 1.5 0 0 1 5 6.5z" />,
  mail: <><rect x="3.5" y="6" width="17" height="12" rx="2" /><path d="m4 7.5 8 6 8-6" /></>,
  music: <><path d="M9 17.5V6l10-2v11.5" /><circle cx="6.5" cy="17.5" r="2.5" /><circle cx="16.5" cy="15.5" r="2.5" /></>,
  video: <><rect x="3.5" y="6" width="17" height="12" rx="2.5" /><path d="m10.5 9.5 4 2.5-4 2.5z" /></>,
  photo: <><rect x="3.5" y="5" width="17" height="14" rx="2.5" /><circle cx="8.5" cy="9.5" r="1.5" /><path d="m4 17 5-4.5 3.5 3 3-2.5 4.5 4" /></>,
  design: <><circle cx="9.5" cy="9.5" r="5" /><path d="M12 12h7.5v7.5H12z" /></>,
  notes: <><path d="m5 19 1-4.5L15.5 5a2.1 2.1 0 0 1 3 3L9 17.5z" /><path d="m13.5 7 3 3" /></>,
  files: <path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" />,
  calendar: <><rect x="4" y="5.5" width="16" height="14" rx="2.5" /><path d="M4 10h16M8.5 3.5v3.5M15.5 3.5v3.5" /></>,
  game: <><rect x="3" y="7.5" width="18" height="10" rx="5" /><path d="M8 10.5v4M6 12.5h4M15 13.5h.01M17.5 11.5h.01" /></>,
  work: <><rect x="3.5" y="8" width="17" height="11" rx="2" /><path d="M9 8V6.5A1.5 1.5 0 0 1 10.5 5h3A1.5 1.5 0 0 1 15 6.5V8M3.5 13h17" /></>,
  home: <path d="M4.5 11 12 4.5l7.5 6.5M6.5 9.5V19h11V9.5" />,
  chart: <path d="M4.5 4.5v15h15M8.5 15.5v-4M12.5 15.5v-8M16.5 15.5v-6" />,
  read: <path d="M12 7c-2-1.5-4.5-2-8-2v13c3.5 0 6 .5 8 2 2-1.5 4.5-2 8-2V5c-3.5 0-6 .5-8 2zM12 7v13" />,
  ai: <path d="M12 4c.8 4.7 3.3 7.2 8 8-4.7.8-7.2 3.3-8 8-.8-4.7-3.3-7.2-8-8 4.7-.8 7.2-3.3 8-8z" />,
  build: <path d="M14.5 5.5a4.5 4.5 0 0 0-5.7 5.7L4 16l4 4 4.800-4.800a4.5 4.5 0 0 0 5.7-5.7L15.5 12.5l-4-4z" />,
};

export function WorkspaceFace({ slot, face }: { slot: WorkspaceSlot; face: SlotFace }) {
  const { number, workspace: { name } } = slot;
  if (face === "name" && name !== number) {
    return <><small className="bar-slot-number">{number}</small><span className="bar-slot-name">{name}</span></>;
  }
  const glyph = face === "glyph" || face === "station" ? workspaceGlyph(name) : null;
  if (glyph) {
    return <>
      <svg className="bar-slot-glyph" viewBox="0 0 24 24" aria-hidden="true" data-glyph={glyph}>{PICTURES[glyph]}</svg>
      <small className="bar-slot-number">{number}</small>
    </>;
  }
  const initial = face === "station" ? name.match(/\p{L}/u)?.[0] : null;
  if (initial) {
    return <>
      <span className="bar-slot-initial" aria-hidden="true">{initial.toLocaleUpperCase()}</span>
      <small className="bar-slot-number">{number}</small>
    </>;
  }
  return <span>{number}</span>;
}
