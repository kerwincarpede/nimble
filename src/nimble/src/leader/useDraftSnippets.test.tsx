import { emit } from "@tauri-apps/api/event";
import { act, renderHook } from "@testing-library/react";
import { useState } from "react";
import { expect, it } from "vitest";
import type { TilingSettings } from "../live-workspaces/tiling";
import { CONFIG_CHANGED_EVENT } from "../runtime/api";
import { mockCommands } from "../test/mockCommands";
import type { SnippetChange } from "./snippetCuts";
import type { MenuItem } from "./types";
import { useDraftSnippets } from "./useDraftSnippets";
import type { WorkspaceLayerDraft } from "./useWorkspaceLayerEditor";

const cut = (key: string, snippet: string): MenuItem => ({ type: "snippet", key, snippet, label: snippet });
const layer = (...items: MenuItem[]): TilingSettings => ({ shortcuts: { direct: { "Alt+1": "back" }, workspaceLayer: { enabled: true, modifier: "Alt", items } } });

it("keeps unsaved Workspace shortcuts and their base in step with a renamed, deleted and restored snippet", async () => {
  mockCommands({});
  const start: WorkspaceLayerDraft = { settings: layer(cut("x", "Email")), base: layer(cut("e", "Email")), folder: "/config", revision: "rev-1", leaderKeys: [] };
  const { result } = renderHook(() => {
    const draft = useState<WorkspaceLayerDraft | null>(start);
    useDraftSnippets(draft);
    return draft[0];
  });
  const change = (snippet: SnippetChange) => act(() => emit(CONFIG_CHANGED_EVENT, { revision: "rev-2", snippet }));
  await change({ kind: "renamed", from: "Email", to: "Address" });
  const renamed = { ...start, settings: layer(cut("x", "Address")), base: layer(cut("e", "Address")) };
  expect(result.current).toEqual(renamed);
  await change({ kind: "removed", name: "Address" });
  expect(result.current).toEqual({ ...start, settings: layer(), base: layer() });
  await change({ kind: "restored", name: "Address", cuts: [{ leader: null, menu: [], at: 0, cut: cut("e", "Address") }] });
  expect(result.current).toEqual(renamed);
});
