import type { Messages } from "../zh-TW";

export const notify: Messages["notify"] = {
  failed: "That didn't work",
  sent: "Sent. A notification should appear in a few seconds.",
  http: "For system notifications, turn on https.",
  httpLink: "Turn it on in Manage › System",
  iosInstall:
    "On iPhone, add AnyBot to the Home Screen first (iOS 16.4 or later).",
  unsupported: "This browser doesn't support system notifications.",
  blocked:
    "The browser is blocking notifications. Click the icon at the left of the address bar, set “Notifications” to “Allow”, then come back and turn it on.",
  card: { sound: "Sound", push: "System notifications", open: "Settings" },
  kind: {
    done: "A Bot finishes something",
    doneHint: "Only when you aren't looking at that chat",
    ask: "A Bot asks you a question",
    approve: "Waiting for your approval",
    approveHint: "When a Bot needs your permission.",
  },
  title: "Notifications",
  close: "Close",
  device: "This device: {device}",
  push: "Show system notifications on this device",
  pushHint: "Works even when AnyBot is closed",
  whatFor: "Notify me when",
  tab: "This tab",
  tabAlert: "Show unread count in the title and play a sound",
  preview: "Preview",
  previewAria: "Preview the sound",
  test: "Send a test notification",
  foot: "When closed, notifications go through Apple/Google push services. The content is encrypted, so they can't read it.",
  doneBody: "Done",
  app: "The desktop app shows system notifications itself, no https needed: when a Bot finishes, asks you, or waits for your approval.",
  testBody: "This is a test notification; seeing it means notifications work",
};
