import { runtime } from "../runtime/api";
import type { KeyLayout, Platform } from "../runtime/types";
import { rememberCharacters, rememberKeyLabels, rememberRecordedKeys } from "./keys";

export async function readKeyLayout(): Promise<KeyLayout> {
  const layout = await runtime({ kind: "keyLayout" });
  rememberKeyLabels(layout.labels, layout.cutPlaces);
  rememberCharacters(layout.characters);
  rememberRecordedKeys(layout.recorded, layout.typed);
  return layout;
}

export async function readyToRecord(platform: Platform): Promise<void> {
  if (platform === "linux") await readKeyLayout().catch(() => {});
}
