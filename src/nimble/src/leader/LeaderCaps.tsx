import { keyParts } from "../app/keys";
import type { Platform } from "../runtime/types";
import { holdLabel } from "./triggers";
import type { Trigger } from "./types";

export default function LeaderCaps({ trigger, platform, size = "xs" }: { trigger: Trigger; platform: Platform; size?: "xs" | "sm" }) {
  if (!trigger.key && trigger.mode !== "hyper") return <span className="leader-caps">No key yet</span>;
  const word = trigger.mode === "tap" ? "Tap " : trigger.mode === "hold" ? `${holdLabel(trigger.key)} ` : "";
  const caps = trigger.mode === "hyper" ? ["Hyper"] : keyParts(trigger.key, platform);
  return (
    <span className="leader-caps">{word}
      {caps.map((cap, index) => <kbd key={`${cap}-${index}`} className={`kc ${size} signal`}>{cap}</kbd>)}
    </span>
  );
}
