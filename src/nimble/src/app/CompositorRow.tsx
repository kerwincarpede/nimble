import { Icon } from "./icons";
import type { CompositorSupport } from "./platform";

export default function CompositorRow({ compositor }: { compositor?: CompositorSupport | null }) {
  if (!compositor) return null;
  return (
    <div className="set-row">
      <div>
        <b>Windows on {compositor.name}</b>
        <p>{compositor.ready ? `Nothing to allow. Nimble asks ${compositor.name} to move and focus windows for Benches, Workspaces and Leader Cuts.` : compositor.reason}</p>
      </div>
      {compositor.ready
        ? <span className="pill ok"><Icon name="check" />Ready</span>
        : <span className="pill warn"><Icon name="warn" />Not available</span>}
    </div>
  );
}
