import type { Messages } from "../zh-TW";

export const code: Messages["code"] = {
  title: "Code",
  openProject: "Open project",
  none: "No projects yet. Pick a folder and ask a Bot to read and change the code in it.",
  noBots: "Add a Bot first, then open a project.",
  failed: "Could not load projects",
  newChat: "New chat in {name}",
  gone: "Folder is gone",
  all: "All {n}",
  waiting: "Needs you",
  running: "Working",
  undone: "Not finished",
  unread: "New reply",
  dialog: "Open project",
  folder: "Project folder",
  folderHint: "A folder on this computer, for example ~/code/my-app",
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
