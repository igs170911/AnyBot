import type { chat as zh } from "../zh/chat";

/** Chat: the ⋯ menu of a message. */
export const chat: typeof zh = {
  menu: {
    copy: "Copy",
    quote: "Reply with quote",
    plain: "Copy as plain text",
    select: "Select text",
    fork: "New conversation from here",
  },
  context: {
    label: "Conversation length",
    used: "{pct}% used",
    detail: "About {tokens} of {window} tokens",
    explain:
      "Past {start}% older parts are summarised in the background; at {stop}% the Bot pauses to summarise first.",
    summarize: "Summarise now",
    working: "Summarising…",
    done: "Summarised once already",
  },
  activity: {
    shell: "Running a command: {cmd}",
    read: "Reading {path}",
    edit: "Editing {path}",
    list: "Looking in {path}",
    search: "Searching for {pattern}",
    terminal: "Using the terminal",
    tool: "Using {name}",
  },
  stepsLine: {
    count: "{n} steps",
    running: "{n} running",
    hide: "Hide steps",
  },
};
