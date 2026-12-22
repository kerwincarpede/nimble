import { createContext, useContext } from "react";

export type SettingsSection = "general" | "appearance" | "leaderMenu" | "permissions" | "configuration" | "privacy" | "updates" | "about";

export const OpenSettingsContext = createContext<(section?: SettingsSection) => void>(() => {});

export function useOpenSettings() {
  return useContext(OpenSettingsContext);
}
