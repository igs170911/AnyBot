import { request } from "../request";

/** One line of the 「/」 menu: a skill a Bot is offered. */
export type SlashSkill = {
  id: number;
  name: string;
  description: string;
  /** What to type after the name (`argument-hint`); may be empty. */
  hint: string;
};

export const skillsApi = {
  /** The skills this Bot is offered (on, and ticked when it knows only some). */
  botSkills: (botId: number) =>
    request<{ skills: SlashSkill[] }>("GET", `/bots/${botId}/skills`).then(
      (r) => r.skills,
    ),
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
  botSkillTicks: (botId: number) =>
    request<{ ids: number[] }>("GET", `/bots/${botId}/skill-ticks`).then(
      (r) => r.ids,
    ),
  setBotSkillTicks: (botId: number, ids: number[]) =>
    request<{ ids: number[] }>("PUT", `/bots/${botId}/skill-ticks`, {
      ids,
    }).then((r) => r.ids),
  trustSkillScripts: (id: number, bot: number) =>
    request<MadeRules>("POST", `/skills/${id}/trust`, { bot }),
  skillAllowedTools: (id: number) =>
    request<{ tools: string[] }>("GET", `/skills/${id}/allowed-tools`).then(
      (r) => r.tools,
    ),
  addSkillToolRules: (id: number, bot: number) =>
    request<MadeRules>("POST", `/skills/${id}/allowed-tools/rules`, { bot }),
};
