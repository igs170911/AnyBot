import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./theme/theme.css";
import "./app.css";
import "./ui/ui.css";
import { registerWorker } from "./lib/pwa";
import { applyTheme } from "./theme/theme";

applyTheme("system");
registerWorker();

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
