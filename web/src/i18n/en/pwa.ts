import type { Messages } from "../zh-TW";

export const pwa: Messages["pwa"] = {
  card: {
    label: "Install as an app",
    title: "Install AnyBot as an app",
    later: "Not now",
    body: "Gets its own window and Dock icon, and notifications still arrive when it's closed.",
    install: "Install",
  },
  close: "Close",
  ios: {
    title: "Add AnyBot to the Home Screen",
    share: "Tap “Share” below",
    add: "Choose “Add to Home Screen”",
    open: "Open AnyBot from the Home Screen",
    note: "Notifications only arrive once it's on the Home Screen (iOS 16.4 or later).",
  },
  app: {
    title: "Install as an app",
  },
  safari: {
    file: "Click “File” in the menu bar",
    dock: "Choose “Add to Dock”",
    open: "Open AnyBot from the Dock",
  },
  manual: {
    body: "Use “Install AnyBot” in the browser menu (some browsers call it “Add to Home Screen”).",
  },
  https: {
    title: "To install as an app, turn on https first",
    body: "You're connected over http, and browsers don't let pages install as apps that way. Turn on https in the System page, then come back to install.",
    go: "Go to System settings",
  },
  offline: {
    title: "Can't reach the host",
    body: "{host} isn't responding. The host may be off, or your phone isn't on the same network.",
    busy: "Connecting…",
    retry: "Try again",
  },
  update: {
    new: "A new version is available",
    go: "Tap to refresh",
  },
};
