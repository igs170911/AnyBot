import type { browser as zh } from "../zh/errBrowser";

export const browser: typeof zh = {
  browser_get_ask:
    "This computer has no Chrome-style browser. How should pages be opened?",
  browser_get_download: "Download Chromium (about {mb} MB, only once)",
  browser_get_skip: "Not now",
  browser_get_system: "Use the system's {name} (no download)",
  browser_need_chrome:
    "This step ({action}) needs a Chrome-style browser; the system one cannot do it. Download Chromium?",
  browser_safari_ask:
    'Safari does not allow remote automation yet. Open Safari, tick "Show features for web developers" under Settings > Advanced, then tick "Allow Remote Automation" in the Develop menu.',
  browser_safari_retry: "It is on, try again",
  browser_allow:
    "Press Allow in Chrome so the Bot can connect to it (1 minute)",
  browser_downloading:
    "No browser on this computer, downloading Chromium {version} (about {mb} MB), please wait",
};
