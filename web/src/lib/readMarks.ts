import { api } from "./api";

const listeners = new Set<(thread: number) => void>();

/** Runs `fn` with the conversation when this device has told the server what it read: marks are the device's own, so no event comes back. */
export function onRead(fn: (thread: number) => void): () => void {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}

/** This device has read `thread` up to `seq`. */
export function markRead(thread: number, seq: number): void {
  api
    .markRead(thread, seq)
    .then(() => {
      for (const l of listeners) l(thread);
    })
    .catch(() => {});
}
