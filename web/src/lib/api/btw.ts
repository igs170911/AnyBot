import { type ModelEvent, postModel } from "./modelStream";

/** A question asked on the side before, and its answer. */
export type Exchange = { question: string; answer: string };

/** Ask on the side of a thread (`/btw`): answered from the conversation, never part of it. */
export function askBtw(
  threadId: number,
  ask: { question: string; earlier: Exchange[] },
  onEvent: (e: ModelEvent) => void,
  signal?: AbortSignal,
): Promise<void> {
  return postModel(`/threads/${threadId}/btw`, ask, onEvent, signal);
}
