import { useEffect, useMemo, useState } from "react";
import { api, type SlashSkill } from "../../lib/api";
import { withAgent } from "./slash";

/**
 * What `botId` is offered in the 「/」 menu, loaded each time it opens (FR-chat-6): its skills, and in `threadId`
 * the commands of the external agent it runs on. Those come later: the agent may have to start first.
 */
export function useBotSkills(
  botId: number,
  threadId: number | null,
  open: boolean,
): SlashSkill[] {
  const [skills, setSkills] = useState<SlashSkill[]>([]);
  const [agent, setAgent] = useState<{ of: number; list: SlashSkill[] }>();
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
  useEffect(() => {
    if (!open || threadId === null) return;
    let live = true;
    api
      .agentCommands(threadId)
      .catch(() => [])
      .then((list) => {
        if (live) setAgent({ of: threadId, list });
      });
    return () => {
      live = false;
    };
  }, [threadId, open]);
  const own = agent && agent.of === threadId ? agent.list : undefined;
  return useMemo(() => withAgent(skills, own ?? []), [skills, own]);
}
