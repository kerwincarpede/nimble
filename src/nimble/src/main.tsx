import React from "react";
import ReactDOM from "react-dom/client";
import "./App.css";
import WindowRoot from "./app/WindowRoot";

const which = new URLSearchParams(window.location.search).get("window");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <WindowRoot which={which} />
  </React.StrictMode>,
);
