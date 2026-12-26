import { createContext, useContext, type ReactNode } from "react";

export type ToastKind = "ok" | "warn" | "info";

export interface ToastAction {
  label: string;
  run: () => void;
}

export const ToastContext = createContext<(text: string, kind?: ToastKind, action?: ToastAction) => void>(() => {});

export interface ToastPlaces {
  shown: ReactNode;
  place: HTMLElement | null;
  claim: (place: HTMLElement) => () => void;
}

export const ToastPlacesContext = createContext<ToastPlaces | null>(null);

export function useToast() {
  return useContext(ToastContext);
}
