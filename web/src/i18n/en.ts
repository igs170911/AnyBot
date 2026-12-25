import { auth } from "./en/auth";
import { avatar } from "./en/avatar";
import { backup } from "./en/backup";
import { bots } from "./en/bots";
import { changes } from "./en/changes";
import { chat } from "./en/chat";
import { code } from "./en/code";
import { err } from "./en/err";
import { face } from "./en/face";
import { flows } from "./en/flows";
import { lib } from "./en/lib";
import { machines } from "./en/machines";
import { manage } from "./en/manage";
import { mcp } from "./en/mcp";
import { mcpApp } from "./en/mcpApp";
import { memory } from "./en/memory";
import { models } from "./en/models";
import { notify } from "./en/notify";
import { now } from "./en/now";
import { outputs } from "./en/outputs";
import { pages } from "./en/pages";
import { palette } from "./en/palette";
import { pwa } from "./en/pwa";
import { schedule } from "./en/schedule";
import { security } from "./en/security";
import { setup } from "./en/setup";
import { shell } from "./en/shell";
import { skills } from "./en/skills";
import { system } from "./en/system";
import { tasks } from "./en/tasks";
import { threads } from "./en/threads";
import { ui } from "./en/ui";
import { update } from "./en/update";
import { gateEn } from "./gate-en";
import type { Messages } from "./zh-TW";

/** English. Must have exactly the keys of zh-TW.ts (the type checks it). */
export const en: Messages = {
  chat,
  changes,
  shell,
  threads,
  palette,
  notify,
  code,
  now,
  outputs,
  pages,
  flows,
  pwa,
  setup,
  auth,
  manage,
  machines,
  mcp,
  mcpApp,
  memory,
  bots,
  avatar,
  face,
  schedule,
  security,
  skills,
  models,
  system,
  backup,
  update,
  tasks,
  ui,
  lib,
  err,
  common: {
    save: "Save",
    cancel: "Cancel",
    confirm: "OK",
    retry: "Retry",
    loading: "Loading",
    clear: "Clear",
    more: "More",
    filter: "Filter",
    close: "Close",
    done: "Done",
    gotIt: "Got it",
    colon: ": ",
    comma: ", ",
    listSep: ", ",
    dot: " · ",
  },
  tips: {
    replyTitle: "Hover an answer for these",
    replyBody:
      "React, reply, and more (copy, regenerate…). On a phone, press and hold.",
    interjectTitle: "You can cut in while the Bot answers",
    interjectBody:
      "Just send: it reads you at its next step. To wait until it is done, use the small arrow next to send; on a phone, press and hold send.",
    step: "{n} of {total}",
  },
  facePresets: {
    name: "My style {n}",
    railPreview: "Rail size preview",
  },
  gate: gateEn,
  stepResult: {
    waiting: "No output yet",
    created: "Created {path}",
    changed: "Changed {path}",
    added: "{n} added",
    removed: "{n} removed",
    cut: "The diff is long; the rest is left out",
    prompt: "Prompt sent to the model",
    promptLoading: "Loading the prompt…",
    promptGone: "The prompt of this step is not available",
    expired: "Content expired (kept for 30 days)",
  },
  files: {
    workDir: "Work folder",
  },
};
