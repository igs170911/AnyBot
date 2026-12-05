import { useEffect } from "react";
import { onServerEvent } from "./eventStream";
import { go } from "./router";

/**
 * The canvas and a Bot's chat side by side (wiki 18 FR-wf-22): the address,
 * the workflow open beside the chat (a message sent there carries it), and
 * jumping there when the Bot of this conversation changes a workflow.
 */

/** `#/automation/<flow>/chat/<bot>/<thread>`: the canvas with that conversation beside it. */
export const flowChatHref = (flow: number, bot: number, thread: number) =>
  `#/automation/${flow}/chat/${bot}/${thread}`;

let beside: number | null = null;

/** The canvas page says which workflow is open beside its chat (null: none). */
export function setCanvasBeside(flow: number | null) {
  beside = flow;
}

/** The workflow open beside the chat, for the message being sent. */
export const canvasBeside = (): number | null => beside;

type Changed = { flow_id?: number; deleted?: boolean; touched?: number[] };

let jumped: { flow: number; ids: number[]; at: number } | null = null;

/**
 * What the change that made the chat jump touched, if it came within `ms`:
 * the canvas opens after that change arrived and still lights it.
 */
export function jumpedFor(flow: number, ms: number): number[] {
  const j = jumped;
  return j && j.flow === flow && Date.now() - j.at < ms ? j.ids : [];
}

/**
 * While this conversation is shown, a workflow its Bot changes opens with the
 * conversation beside it (`on` false on a phone, which has no canvas, FR-wf-2).
 */
export function useFollowFlows(
  bot: number,
  thread: number | null,
  on: boolean,
) {
  useEffect(() => {
    if (!on || thread === null) return;
    return onServerEvent((ev) => {
      if (ev.kind !== "flow.changed" || ev.thread_id !== thread) return;
      const b = ev.body as Changed;
      if (!b.flow_id || b.deleted || !b.touched) return;
      const to = flowChatHref(b.flow_id, bot, thread);
      jumped = { flow: b.flow_id, ids: b.touched, at: Date.now() };
      if (window.location.hash !== to) go(to);
    });
  }, [bot, thread, on]);
}
