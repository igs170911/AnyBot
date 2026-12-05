/**
 * The canvas and a Bot's chat side by side (wiki 18 FR-wf-22): the address,
 * and the workflow open beside the chat (a message sent there carries it).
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
