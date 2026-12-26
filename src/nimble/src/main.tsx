import React from "react";
import ReactDOM from "react-dom/client";
import "./App.css";
import WindowRoot from "./app/WindowRoot";
import { ignoreStrayDrops } from "./app/strayDrops";
import { leaveComposingKeysToInputMethod } from "./app/composition";
import { followReducedMotion } from "./app/motion";

const which = new URLSearchParams(window.location.search).get("window");

leaveComposingKeysToInputMethod(window);
ignoreStrayDrops(window);
followReducedMotion();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <WindowRoot which={which} />
  </React.StrictMode>,
);
