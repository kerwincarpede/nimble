import "./windowFonts";
import App from "../App";
import { focusClickedButtons } from "./clickFocus";
import { followTheme } from "./theme";

followTheme();
focusClickedButtons(window);

export default function MainWindow() {
  return <App />;
}
