import type { Messages } from "./zh-TW";

/** English. Must have exactly the keys of zh-TW.ts (the type checks it). */
export const en: Messages = {
  common: {
    save: "Save",
    cancel: "Cancel",
    close: "Close",
    done: "Done",
    gotIt: "Got it",
  },
  tips: {
    replyTitle: "Hover an answer for these",
    replyBody:
      "React, reply, and more (copy, regenerate…). On a phone, press and hold.",
    interjectTitle: "You can cut in while the Bot answers",
    interjectBody:
      "While the Bot is answering and you have typed something, a small arrow appears next to send: choose “Interject now”. On a phone, press and hold send.",
    step: "{n} of {total}",
  },
  facePresets: {
    name: "My style {n}",
    railPreview: "Rail size preview",
  },
};
