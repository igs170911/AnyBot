import { useEffect, useState } from "react";
import { api, type SlashSkill } from "../../lib/api";

/** The skills `botId` is offered, loaded each time the 「/」 menu opens (FR-chat-6). */
export function useBotSkills(botId: number, open: boolean): SlashSkill[] {
  const [skills, setSkills] = useState<SlashSkill[]>([]);
  useEffect(() => {
    if (!open) return;
    let live = true;
    api
      .botSkills(botId)
      .then((list) => {
        if (live) setSkills(list);
      })
      .catch(() => {
        if (live) setSkills([]);
      });
    return () => {
      live = false;
    };
  }, [botId, open]);
  return skills;
}
