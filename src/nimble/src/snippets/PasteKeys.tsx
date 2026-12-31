import { Icon } from "../app/icons";
import { keyParts } from "../app/keys";
import { useHost } from "../app/platform";
import { keyCap } from "../leader/menuKeys";
import { tapOrHold } from "../leader/triggers";
import type { PasteRoute } from "./routes";

function useCaps({ leader: { trigger }, keys }: PasteRoute): { leader: string[]; menu: string[] } {
  const { platform } = useHost();
  return {
    leader: trigger.mode === "hyper" ? ["Hyper"] : keyParts(trigger.key, platform),
    menu: keys.map((key) => keyCap(key, platform)),
  };
}

export function RouteCaps({ route }: { route: PasteRoute }) {
  const { leader, menu } = useCaps(route);
  return (
    <span className="snip-caps">
      {leader.map((cap, index) => <kbd key={`leader-${index}`} className="kc xs signal">{cap}</kbd>)}
      {menu.map((cap, index) => <kbd key={`menu-${index}`} className="kc xs">{cap}</kbd>)}
    </span>
  );
}

export function PasteRouteButton({ route, onOpen }: { route: PasteRoute; onOpen: () => void }) {
  const { trigger } = route.leader;
  const { leader, menu } = useCaps(route);
  const how = trigger.mode === "hold" && !tapOrHold(trigger) ? "To paste, hold" : "Paste with";
  return (
    <button type="button" className="snip-route" title="Show in Leader Cuts" aria-label={[how, ...leader, ...menu].join(" ")} onClick={onOpen}>
      <span>{how}</span><RouteCaps route={route} />
    </button>
  );
}

export function GiveKeyButton({ onGive }: { onGive: () => void }) {
  return <button type="button" className="btn sm ghost snip-give" title="Add a key that pastes this snippet" onClick={onGive}><Icon name="key" />Give it a key</button>;
}
