import type { Messages } from "../zh-TW";

export const update: Messages["update"] = {
  title: "Updates",
  version: "Version",
  latest: "Up to date",
  never: "Not checked yet",
  noSource: "No update source is set",
  available: "Version {version} is out",
  check: "Check now",
  auto: "Check every day",
  autoSaved: "Check every day",
  notes: "What changed",
  install: "Update",
  installing: "Updating…",
  confirmTitle: "Update to {version}?",
  packageConfirm:
    "AnyBot will verify the installer and back up your data. Complete installation on the host and restart AnyBot.",
  packageReady:
    "The installer opened on the host. Restart AnyBot after installation. Installer saved to {path}",
  packageLinux:
    "Verified package saved to {path} on the host. Install it with your system package manager.",
  confirmBody:
    "A backup is made first, then the new version takes over and AnyBot restarts; work in progress goes on after the restart.",
  failed: "The update failed; the version before is back ({why})",
  done: "Updated to {version}",
  checkFailed: "The last check failed: {why}",
  dot: "New version",
};
