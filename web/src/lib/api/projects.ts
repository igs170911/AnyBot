import type { ChatThread } from "../chatTypes";
import { request } from "../request";

/** A project folder and the conversations that work in it, the newest first. */
export type Project = {
  dir: string;
  name: string;
  /** Whether the folder is still there. */
  there: boolean;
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
};

/** What a project is called: the last part of its folder. */
export const projectName = (dir: string): string =>
  dir.split(/[\\/]/).pop() || dir;
