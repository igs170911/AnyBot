/** Ctrl+K without the keys: a button elsewhere opens the palette. */
const listeners = new Set<() => void>();

export function openPalette() {
  for (const l of listeners) l();
}

export function onOpenPalette(open: () => void): () => void {
  listeners.add(open);
  return () => {
    listeners.delete(open);
  };
}
