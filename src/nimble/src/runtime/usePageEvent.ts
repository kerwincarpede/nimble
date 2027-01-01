import { listen, type EventCallback, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import type { SnippetChange } from "../leader/snippetCuts";
import { CONFIG_CHANGED_EVENT } from "./api";

/**
 * Listens for an app event while the page is open. The page always stops
 * listening when it closes, even when it closes before the listener is ready,
 * and a new handler never starts a second listener.
 */
export function usePageEvent<T>(event: string, handler: EventCallback<T>, enabled = true) {
  const latest = useRef(handler);
  useEffect(() => {
    latest.current = handler;
  });
  useEffect(() => {
    if (!enabled) return;
    let closed = false;
    let stop: UnlistenFn | undefined;
    listen<T>(event, (heard) => {
      if (!closed) latest.current(heard);
    })
      .then((unlisten) => {
        if (closed) unlisten();
        else stop = unlisten;
      })
      .catch(() => {});
    return () => {
      closed = true;
      stop?.();
    };
  }, [event, enabled]);
}

/** What `runtime://config-changed` carries; older senders leave it empty. */
export interface ConfigChange {
  revision?: string;
  file?: string;
  snippet?: SnippetChange;
}

/**
 * Calls `reload` when the configuration changes on disk, with the change, and,
 * when `focus` is set, when the window gets focus, with `null`. Each page keeps
 * its own first load, timing and conflict handling.
 */
export function useConfigReload(reload: (change: ConfigChange | null) => void, { focus = false, enabled = true }: { focus?: boolean; enabled?: boolean } = {}) {
  const latest = useRef(reload);
  useEffect(() => {
    latest.current = reload;
  });
  usePageEvent<ConfigChange | null | undefined>(CONFIG_CHANGED_EVENT, ({ payload }) => latest.current(payload ?? {}), enabled);
  useEffect(() => {
    if (!focus || !enabled) return;
    const focused = () => latest.current(null);
    window.addEventListener("focus", focused);
    return () => window.removeEventListener("focus", focused);
  }, [focus, enabled]);
}

/**
 * Orders replies: `ask()` before a request returns a check that is true only
 * while no newer request was asked and nothing newer was `settle`d since.
 */
export interface ReplyOrder {
  ask: () => () => boolean;
  settle: () => void;
}

function replyOrder(): ReplyOrder {
  let counter = 0;
  return {
    ask: () => {
      const mine = ++counter;
      return () => mine === counter;
    },
    settle: () => {
      counter += 1;
    },
  };
}

export function useLatestReply(): ReplyOrder {
  return useState(replyOrder)[0];
}
