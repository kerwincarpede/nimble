import type { WorkspaceLayout } from "./api";
import type { Page } from "./page";
import { layoutTitle } from "./zones/settings";

export interface TrailStep {
  name: string;
  layout: WorkspaceLayout | undefined;
  open?: Page;
}

export default function LayoutTrail({ steps, onOpen }: { steps: TrailStep[]; onOpen: (page: Page) => void }) {
  if (steps.filter((step) => step.layout).length < 2) return null;
  const shown = steps.filter((step, index) => step.layout || index === steps.length - 1);
  const winner = shown.map((step) => !!step.layout).lastIndexOf(true);
  return (
    <ol className="wp-trail" aria-label="Where this layout comes from">
      {shown.map(({ name, layout, open }, index) => {
        const body = <><span>{name}</span>{" "}<b>{layout ? layoutTitle(layout) : "Follows"}</b></>;
        return (
          <li key={index} className={index === winner ? "won" : undefined} aria-current={index === winner ? "true" : undefined}>
            {open ? <button type="button" onClick={() => onOpen(open)}>{body}</button> : <span className="wp-trail-here">{body}</span>}
          </li>
        );
      })}
    </ol>
  );
}
