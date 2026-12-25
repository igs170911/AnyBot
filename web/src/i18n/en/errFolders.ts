import type { folders as zh } from "../zh/errFolders";

export const folders: typeof zh = {
  workdir_outside: "That place is not inside the work folder",
  workdir_offline:
    "This machine is offline, so its work folder cannot be shown",
  project_missing: "There is no such folder on this computer: {path}",
  project_own: "AnyBot keeps its own data here, so it cannot be a project",
  project_wide: "That covers too much. Pick the folder of the project itself",
  project_none: "The project folder of this chat is gone",
  project_no_git: "There is no git on this computer, so changes cannot be kept",
  project_too_big:
    "There are too many or too large files in the folder to keep changes",
  project_not_kept: "Nothing was kept from that time, so it cannot go back",
  project_in_the_way: "Not put back: your {why} would be overwritten too",
  project_failed: "No file was touched, something went wrong: {why}",
  project_busy: "A Bot is working in this project. Go back once it is done",
  project_rewound: "Put {n} files of the project back",
  project_rewind_undone: "Undone: {n} files are as before going back",
  workdir_root: "The work folder itself cannot be deleted",
  workdir_paths: "Pick between 1 and 500 items to delete",
  workdir_delete_failed: "It could not be deleted",
  workdir_exists: "That name already exists",
  workdir_bad_name:
    "Name cannot be empty or contain slashes or control characters",
  workdir_op_failed: "Could not complete the file operation",
};
