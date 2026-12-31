import { request } from "../request";

/** One line of the 「/」 menu: a skill a Bot is offered. */
export type SlashSkill = {
  id: number;
  name: string;
  description: string;
  /** What to type after the name (`argument-hint`); may be empty. */
  hint: string;
  /** The external agent this is a command of (「Claude Code」); not set for AnyBot's own. */
  agent?: string;
};

export const skillsApi = {
  /** The skills this Bot is offered (on, and ticked when it knows only some). */
  botSkills: (botId: number) =>
    request<{ skills: SlashSkill[] }>("GET", `/bots/${botId}/skills`).then(
      (r) => r.skills,
    ),

  /** The `/` commands of the external agent this conversation talks to; none when its Bot runs on no agent. */
  agentCommands: (threadId: number) =>
    request<{
      agent: string;
      commands: { name: string; description: string; hint: string }[];
    }>("GET", `/threads/${threadId}/agent-commands`).then((r) =>
      // ids of their own: they are no skills, and the menu's `/btw` is -1
      r.commands.map(
        (c, i): SlashSkill => ({ ...c, id: -2 - i, agent: r.agent }),
      ),
    ),
};

/** Deterministic settled quality counts for one skill. */
export type SkillStats = {
  ok: number;
  failed: number;
  stopped: number;
  current_ok: number;
  current_failed: number;
  fail_streak: number;
  needs_attention: boolean;
};

/** One skill of the library, as the settings and the skills page list it. */
export type SkillInfo = {
  id: number;
  name: string;
  description: string;
  source: string;
  enabled: boolean;
  version: number;
  uses: number;
  scripts: number;
  last_used_ms: number | null;
  last_thread_id: number | null;
  deleted_ms: number | null;
  /** `invoke: manual`: the Bot uses it only when you type `/name`. */
  manual: boolean;
  /** Whether this skill appears in the chat `/` menu (false = background-only). */
  slash_visible?: boolean;
  stats?: SkillStats;
};

/** One file of a skill: its size, and whether it is a script. */
export type SkillFileInfo = { path: string; size: number; script: boolean };

export type SkillVersionInfo = {
  version: number;
  created_ms: number;
  note: string;
};

/** A Bot that knows a skill. */
export type SkillBot = { id: number; name: string };

/** One file that differs between two versions; `lines` are `+ …` and `- …`. */
export type FileChange = {
  path: string;
  kind: "added" | "changed" | "removed";
  lines: string[];
};

/** Everything the page of one skill shows. */
export type SkillDetail = {
  skill: SkillInfo;
  files: SkillFileInfo[];
  versions: SkillVersionInfo[];
  bots: SkillBot[];
  uses: {
    bot_id: number;
    thread_id: number;
    used_ms: number;
    version?: number | null;
    outcome?: string | null;
  }[];
  /** Scripts that can be trusted and how many already are; null when unknown. */
  trust: { total: number; trusted: number } | null;
  /** The `allowed-tools` the SKILL.md lists. */
  tools: string[];
};

/** What 「trust the scripts」 and 「add rules like this」 made. */
export type MadeRules = {
  rules: { id: number; category: string; action: string; target: string }[];
  skipped: string[];
};

export const skillLibraryApi = {
  skills: (deleted = false) =>
    request<{ skills: SkillInfo[] }>(
      "GET",
      `/skills${deleted ? "?deleted=true" : ""}`,
    ).then((r) => r.skills),
  setSkillEnabled: (id: number, enabled: boolean) =>
    request<{ id: number; enabled: boolean }>("PUT", `/skills/${id}/enabled`, {
      enabled,
    }),
  setSkillSlash: (id: number, visible: boolean) =>
    request<{ id: number; slash_visible: boolean }>(
      "PUT",
      `/skills/${id}/slash`,
      { visible },
    ),
  botSkillTicks: (botId: number) =>
    request<{ ids: number[] }>("GET", `/bots/${botId}/skill-ticks`).then(
      (r) => r.ids,
    ),
  setBotSkillTicks: (botId: number, ids: number[]) =>
    request<{ ids: number[] }>("PUT", `/bots/${botId}/skill-ticks`, {
      ids,
    }).then((r) => r.ids),
  trustSkillScripts: (id: number, bot?: number) =>
    request<MadeRules>("POST", `/skills/${id}/trust`, { bot }),
  skillAllowedTools: (id: number) =>
    request<{ tools: string[] }>("GET", `/skills/${id}/allowed-tools`).then(
      (r) => r.tools,
    ),
  addSkillToolRules: (id: number, bot?: number) =>
    request<MadeRules>("POST", `/skills/${id}/allowed-tools/rules`, { bot }),
  skill: (id: number) => request<SkillDetail>("GET", `/skills/${id}`),
  skillFile: (id: number, path: string, version?: number) =>
    request<{ path: string; text: string | null }>(
      "GET",
      `/skills/${id}/file?path=${encodeURIComponent(path)}${version ? `&version=${version}` : ""}`,
    ),
  editSkillMd: (id: number, text: string) =>
    request<{ id: number; version: number }>("PUT", `/skills/${id}/md`, {
      text,
    }),
  skillDiff: (id: number, from: number, to: number) =>
    request<{ changes: FileChange[] }>(
      "GET",
      `/skills/${id}/diff?from=${from}&to=${to}`,
    ).then((r) => r.changes),
  restoreSkill: (id: number, version: number) =>
    request<{ id: number; version: number }>("POST", `/skills/${id}/restore`, {
      version,
    }),
  deleteSkill: (id: number) =>
    request<{ id: number }>("DELETE", `/skills/${id}`),
  undeleteSkill: (id: number) =>
    request<{ id: number }>("POST", `/skills/${id}/undelete`, {}),
};
