import { createContext } from "react";

export const OpenSetupContext = createContext<(start?: "new" | "quick") => void>(() => {});
