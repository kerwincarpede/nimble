import { useRef } from "react";
import type { TilingSettings } from "../live-workspaces/tiling";
import { useConfigReload } from "../runtime/usePageEvent";
import { draftAfter, tilingAfter, type DeletedFrom } from "./snippetCuts";
import type { WorkspaceLayerDraftState } from "./useWorkspaceLayerEditor";

export function useDraftSnippets([draft, setDraft]: WorkspaceLayerDraftState) {
  const deleted = useRef<DeletedFrom<TilingSettings> | null>(null);
  useConfigReload((change) => {
    const snippet = change?.snippet;
    if (!snippet || !draft) return;
    setDraft({
      ...draft,
      settings: draftAfter(draft.settings, snippet, tilingAfter, deleted),
      base: tilingAfter(draft.base, snippet),
    });
  });
}
