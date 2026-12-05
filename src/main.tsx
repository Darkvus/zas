import { getCurrentWindow } from "@tauri-apps/api/window";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { Capture } from "./capture/Capture";
import { Settings } from "./Settings";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("Missing #root element");

// One page serves every window: the launcher, the screenshot and the settings.
const label = getCurrentWindow().label;
const screenshot = label === "capture";
document.documentElement.classList.toggle("capture-view", screenshot);
document.documentElement.classList.toggle("settings-view", label === "settings");

createRoot(root).render(
  <StrictMode>{screenshot ? <Capture /> : label === "settings" ? <Settings /> : <App />}</StrictMode>,
);
