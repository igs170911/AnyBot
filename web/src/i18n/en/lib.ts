import type { Messages } from "../zh-TW";

export const lib: Messages["lib"] = {
  locality: {
    local: "This machine",
    lan: "Local network",
    cloud: "Cloud",
  },
  sendsToAgent: "Chats are sent to {name}'s cloud service",
  sendsTo: "Chats are sent to {host} ({where})",
  notifyOn: "On",
  notifyOff: "Off",
  thisDevice: "This device",
  browser: "Browser",
  installedAsApp: " (installed as an app)",
  plainCode: "code",
  plainImage: "image",
  pushIncomplete: "The browser did not return a complete subscription",
  resetAt: "Resets {when}",
};
