import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { Logo } from "./icons";
import "@fontsource-variable/inter/index.css";
import "@fontsource-variable/jetbrains-mono/index.css";
import "./styles.css";

// The small note in the corner of the screen is this same page with only a line of text. It can't reach the vault.
const words = new URLSearchParams(location.hash.slice(1)).get("notice");
if (words !== null) document.documentElement.dataset.theme = localStorage.getItem("strongbox-theme") === "dark" ? "dark" : "light";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {words === null ? <App /> : <div className="corner-note"><Logo size={40} /><p>{words}</p></div>}
  </React.StrictMode>,
);
