import { Icon } from "../app/icons";
import { keyParts } from "../app/keys";
import { useHost } from "../app/platform";
import { keyCap } from "../leader/menuKeys";
import { tapOrHold } from "../leader/triggers";
import { openedBy, type FreedKey, type PasteRoute } from "./routes";

function useCaps({ opens, keys }: FreedKey): { leader: string[]; menu: string[] } {
  const { platform } = useHost();
  return {
    leader: opens === null ? ["Hyper"] : opens ? keyParts(opens, platform) : [],
    menu: keys.map((key) => keyCap(key, platform)),
  };
}

export function KeyCaps(key: FreedKey) {
  const { leader, menu } = useCaps(key);
  return (
    <span className="snip-caps">
      {leader.map((cap, index) => <kbd key={`leader-${index}`} className="kc xs signal">{cap}</kbd>)}
      {menu.map((cap, index) => <kbd key={`menu-${index}`} className="kc xs">{cap}</kbd>)}
    </span>
  );
}

export function RouteCaps({ route }: { route: PasteRoute }) {
  return <KeyCaps opens={openedBy(route.leader)} keys={route.keys} />;
}

export function PasteRouteButton({ route, onOpen }: { route: PasteRoute; onOpen: () => void }) {
  const { trigger } = route.leader;
  const { leader, menu } = useCaps({ opens: openedBy(route.leader), keys: route.keys });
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
