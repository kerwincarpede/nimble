import { useContext } from "react";
import { plateStyle } from "../live-workspaces/presentation";
import { DeskColors } from "./deskColors";

export function DeskTag({ name }: { name: string }) {
  const colour = useContext(DeskColors)[name];
  return <span className={`bench-desk${colour ? "" : " plain"}`} style={colour ? plateStyle(colour, 0) : undefined}>{name}</span>;
}
