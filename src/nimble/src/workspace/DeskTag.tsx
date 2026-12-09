import { useContext } from "react";
import { plateStyle } from "../live-workspaces/presentation";
import { DeskColors } from "./deskColors";
import { workspaceName } from "../live-workspaces/keyBindings";

export function DeskTag({ name: reference }: { name: string }) {
  const name = workspaceName(reference);
  const colour = useContext(DeskColors)[name];
  return <span className={`bench-desk${colour ? "" : " plain"}`} style={colour ? plateStyle(colour, 0) : undefined}>{name}</span>;
}
