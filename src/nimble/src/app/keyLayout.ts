import { runtime } from "../runtime/api";
import type { KeyLayout, Platform } from "../runtime/types";
import { rememberKeyLabels, rememberRecordedKeys } from "./keys";

export async function readKeyLayout(): Promise<KeyLayout> {
  const layout = await runtime({ kind: "keyLayout" });
  rememberKeyLabels(layout.labels);
  rememberRecordedKeys(layout.recorded);
  return layout;
}

export async function readyToRecord(platform: Platform): Promise<void> {
  if (platform === "linux") await readKeyLayout().catch(() => {});
}
