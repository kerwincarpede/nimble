import { createContext, useContext } from "react";

export const OpenSnippetsContext = createContext<(() => void) | null>(null);

export function useOpenSnippets() {
  return useContext(OpenSnippetsContext);
}
