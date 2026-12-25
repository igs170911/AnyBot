import { api } from "./api";
import { go } from "./router";

/**
 * Make a new conversation for the Bot and open it. Started from another one
 * (`beside`) that works in a project, it works in the same project.
 */
export async function newThread(botId: number, beside?: number) {
  const project = beside ? (await api.threadById(beside)).project : null;
  const t = await api.createThread(botId, project);
  go(`#/chat/${botId}/${t.id}`);
}
