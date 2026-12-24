import { request } from "../request";

/** One backup file that can be restored. */
export type Backup = {
  name: string;
  at_ms: number;
  bytes: number;
  /** Kept as a week's, older than the daily ones (「（週）」). */
  weekly: boolean;
};

/** How the last backup went: the `backup.done` / `backup.failed` event. */
export type BackupRun = {
  ok: boolean;
  at_ms: number;
  detail: {
    name?: string;
    auto?: boolean;
    dir?: string;
    /** The chosen folder could not be written; it went to the default one. */
    failed_dir?: string;
    why?: string;
  };
};

export type Backups = {
  items: Backup[];
  /** A backup asked for with 「立即備份」 is being made. */
  running: boolean;
  last: BackupRun | null;
  dir: string;
  default_dir: string;
};

/** The name an uploaded file is restored by. */
export const UPLOADED = "upload";

export const backupsApi = {
  backups: () => request<Backups>("GET", "/backups"),
  /** Only starts it: `backups` says while it is `running` and how it went (`last`). */
  backUpNow: () => request<{ running: boolean }>("POST", "/backups"),
  /** Check and keep a backup file the user picked; restore it as `upload`. */
  uploadBackup: (file: Blob) =>
    request<Backup>("POST", "/backups/upload", file),
  /**
   * Restore, then AnyBot restarts. A 409 means another computer's backup:
   * ask for its recovery words and send them along.
   */
  restoreBackup: (name: string, words?: string) =>
    request<{ restarting: boolean }>("POST", "/backups/restore", {
      name,
      ...(words ? { words } : {}),
    }),
};

/** Where a backup file downloads from. */
export function backupUrl(name: string): string {
  return `/api/backups/file/${encodeURIComponent(name)}`;
}
