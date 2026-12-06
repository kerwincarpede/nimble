import { createContext, useContext } from "react";

export type ToastKind = "ok" | "warn" | "info";

export interface ToastAction {
  label: string;
  run: () => void;
}

export const ToastContext = createContext<(text: string, kind?: ToastKind, action?: ToastAction) => void>(() => {});

export function useToast() {
  return useContext(ToastContext);
}
