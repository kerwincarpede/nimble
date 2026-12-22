import "./windowFonts";
import DropZoneWindow from "../dropzone/DropZoneWindow";
import { followTheme } from "./theme";

followTheme();

export default function DropPreviewWindow() {
  return <DropZoneWindow />;
}
