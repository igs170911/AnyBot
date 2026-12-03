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
