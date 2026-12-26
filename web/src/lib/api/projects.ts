import type { ChatThread } from "../chatTypes";
import { request } from "../request";

/** A project folder and the conversations that work in it, the newest first. */
export type Project = {
  dir: string;
  name: string;
  /** Whether the folder is still there. */
  there: boolean;
  /** Whether it uses git: then a conversation can have a copy of its own. */
  git: boolean;
  /** The command that runs when a Bot is done changing it. */
  check: string | null;
  threads: ChatThread[];
};

/** One folder of the computer AnyBot runs on, to pick a project from. */
export type FolderLook = {
  path: string;
  up: string | null;
  folders: string[];
  /** Whether it can be a project itself. */
  ready: boolean;
};

export const projectsApi = {
  projects: () =>
    request<{ projects: Project[] }>("GET", "/projects").then(
      (r) => r.projects,
    ),
  folders: (path: string) =>
    request<FolderLook>(
      "GET",
      `/projects/folders?path=${encodeURIComponent(path)}`,
    ),
  /** Set the command that runs after changes; an empty one takes it away. */
  setCheck: (dir: string, command: string) =>
    request<{ command: string }>("PUT", "/projects/check", { dir, command }),
  /** Get a project from GitHub (or find the one that was got before): its folder. */
  clone: (url: string) =>
    request<{ path: string }>("POST", "/projects/clone", { url }).then(
      (r) => r.path,
    ),
};

/** Whether the words name a project on the net, not a folder. */
export const isAddress = (words: string): boolean =>
  /^\s*(https?:\/\/|ssh:\/\/|git@|github\.com\/)/i.test(words);

/** What a project is called: the last part of its folder. */
export const projectName = (dir: string): string =>
  dir.split(/[\\/]/).pop() || dir;
