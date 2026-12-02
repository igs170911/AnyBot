/** Whether the "new version" banner shows: a new worker is waiting and the person has not closed it. */
export type UpdateState = { ready: boolean; dismissed: boolean };

export function bannerVisible(s: UpdateState): boolean {
  return s.ready && !s.dismissed;
}

export function createUpdateStore() {
  let state: UpdateState = { ready: false, dismissed: false };
  const listeners = new Set<() => void>();
  const set = (next: UpdateState) => {
    state = next;
    for (const l of listeners) l();
  };
  return {
    get: () => state,
    subscribe(fn: () => void) {
      listeners.add(fn);
      return () => listeners.delete(fn);
    },
    /** A new version is ready (a new offer shows the banner again). */
    offer: () => set({ ready: true, dismissed: false }),
    /** Hidden until the next page load. */
    dismiss: () => set({ ...state, dismissed: true }),
  };
}
