import "./windowFonts";
import OverlayWindow from "../leader/OverlayWindow";
import { followTheme } from "./theme";

followTheme();

export default function LeaderMenuWindow() {
  return <OverlayWindow />;
}
