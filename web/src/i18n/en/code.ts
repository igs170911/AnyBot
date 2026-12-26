import type { Messages } from "../zh-TW";

export const code: Messages["code"] = {
  title: "Code",
  openProject: "Open project",
  none: "No projects yet. Pick a folder and ask a Bot to read and change the code in it.",
  noBots: "Add a Bot first, then open a project.",
  failed: "Could not load projects",
  newChat: "New chat in {name}",
  newCopy:
    "New chat in a copy of {name}, on a branch of its own: chats do not get in each other's way",
  copied:
    "Copied from the last commit. Changes that are not committed are not in it.",
  own: "Own copy",
  after: "Command to run after changes to {name}",
  afterShown: "{dir} · runs after changes: {command}",
  afterTitle: "Run after changes",
  afterLabel: "Command",
  afterExample: "For example npm test or make check",
  afterHint:
    "Runs once when a Bot has changed files here and is about to answer. If it fails, the Bot fixes it first, 3 tries at most. Leave it empty to run nothing.",
  get: "Get it and start",
  getHint:
    "It goes into the AnyBot/projects folder of this computer. For a private project, sign in to GitHub on this computer first.",
  getting: "Getting it from GitHub",
  gone: "Folder is gone",
  all: "All {n}",
  waiting: "Needs you",
  running: "Working",
  undone: "Not finished",
  unread: "New reply",
  dialog: "Open project",
  folder: "Project folder",
  folderHint:
    "A folder on this computer, for example ~/code/my-app, or a GitHub address",
  inside: "Folders inside",
  up: "Up",
  noInside: "No folders inside",
  who: "Give it to",
  level: "Let {name} change files in the project and run developer commands",
  levelHint:
    "If this is off, it may ask before each change or command. This changes the permissions of {name}; you can adjust them in its settings.",
  start: "Start",
  openAll: "See all projects: {dir}",
};
