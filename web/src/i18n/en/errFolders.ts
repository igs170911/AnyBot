import type { folders as zh } from "../zh/errFolders";

export const folders: typeof zh = {
  workdir_outside: "That place is not inside the work folder",
  workdir_offline:
    "This machine is offline, so its work folder cannot be shown",
  project_missing: "There is no such folder on this computer: {path}",
  project_own: "AnyBot keeps its own data here, so it cannot be a project",
  project_wide: "That covers too much. Pick the folder of the project itself",
  workdir_root: "The work folder itself cannot be deleted",
  workdir_paths: "Pick between 1 and 500 items to delete",
  workdir_delete_failed: "It could not be deleted",
  workdir_exists: "That name already exists",
  workdir_bad_name:
    "Name cannot be empty or contain slashes or control characters",
  workdir_op_failed: "Could not complete the file operation",
};
