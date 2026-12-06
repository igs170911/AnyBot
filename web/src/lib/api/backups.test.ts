import { expect, it } from "vitest";
import { backupsApi, backupUrl } from "./backups";
import { runCases } from "./cases.testutil";

runCases("backup_requests", [
  { name: "backups", call: () => backupsApi.backups(), route: "GET /backups" },
  {
    name: "backUpNow",
    call: () => backupsApi.backUpNow(),
    route: "POST /backups",
  },
  {
    name: "restore",
    call: () => backupsApi.restoreBackup("a.db"),
    route: "POST /backups/restore",
    body: { name: "a.db" },
  },
  {
    name: "restoreWithWords",
    call: () => backupsApi.restoreBackup("upload", "w1 w2"),
    route: "POST /backups/restore",
    body: { name: "upload", words: "w1 w2" },
  },
]);

it("a backup downloads from its own address", () => {
  expect(backupUrl("anybot 1.db")).toBe("/api/backups/file/anybot%201.db");
});
