import type { InstallCard, SkillDetail, SkillInfo } from "../../../lib/api";

export const info = (
  id: number,
  name: string,
  over: Partial<SkillInfo> = {},
): SkillInfo => ({
  id,
  name,
  description: `${name} what for`,
  source: "builtin",
  enabled: true,
  version: 2,
  uses: 3,
  scripts: 1,
  last_used_ms: null,
  last_thread_id: null,
  deleted_ms: null,
  manual: false,
  ...over,
});

export const detail = (over: Partial<SkillDetail> = {}): SkillDetail => ({
  skill: info(7, "xlsx"),
  files: [
    { path: "SKILL.md", size: 80, script: false },
    { path: "scripts/run.py", size: 2048, script: true },
  ],
  versions: [
    { version: 2, created_ms: 2000, note: "edit" },
    { version: 1, created_ms: 1000, note: "install" },
  ],
  bots: [{ id: 1, name: "Ann" }],
  uses: [{ bot_id: 1, thread_id: 9, used_ms: 3000 }],
  trust: { total: 2, trusted: 1 },
  tools: ["Bash(frobnicate:*)", "Read"],
  ...over,
});

export const card = (over: Partial<InstallCard> = {}): InstallCard => ({
  id: 5,
  source: "upload",
  source_ref: "",
  name: "xlsx",
  description: "make sheets",
  files: [
    { path: "SKILL.md", size: 80, script: false },
    { path: "scripts/run.py", size: 10, script: true },
  ],
  scripts: 1,
  update: null,
  bots: [{ id: 1, name: "Ann" }],
  ...over,
});
