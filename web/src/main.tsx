import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./theme/theme.css";
import "./theme/looks.css";
import "./app.css";
import "./ui/ui.css";
import "./theme/touch.css";
import { watchKeyboard } from "./lib/keyboard";
import { registerWorker } from "./lib/pwa";
import { applyLook, LOOKS, type LookName } from "./theme/looks";
import { applyTheme } from "./theme/theme";

applyTheme("system");
for (const name of Object.keys(LOOKS) as LookName[]) applyLook(name, null);
registerWorker();
watchKeyboard();

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
