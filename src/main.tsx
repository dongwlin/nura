import React from "react";
import ReactDOM from "react-dom/client";
import { HeroUIProvider } from "@heroui/react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";

function getWindowLabel() {
  try {
    return getCurrentWindow().label;
  } catch {
    return "main";
  }
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <HeroUIProvider>
      <App windowLabel={getWindowLabel()} />
    </HeroUIProvider>
  </React.StrictMode>,
);
