import type { LiveInput } from "./liveInput";

/** The keys a finger presses first and lets go: they are held for the next key only. */
export type Mod = "ctrl" | "alt" | "shift" | "meta";

const ORDER: Mod[] = ["ctrl", "alt", "shift", "meta"];

/** Press or let go one of them. */
export function toggled(mods: readonly Mod[], mod: Mod): Mod[] {
  return ORDER.filter((m) => mods.includes(m) !== (m === mod));
}

/** One character a key can be held with: not a Chinese word, not several letters. */
export function oneKey(text: string): boolean {
  return /^[ -~]$/.test(text);
}

/**
 * `input` with `mods` held, or `null` when it is nothing they are held for (words, the mouse): it goes as it is
 * and they stay held for the key that comes.
 */
export function withMods(
  mods: readonly Mod[],
  input: LiveInput,
): LiveInput | null {
  if (mods.length === 0) return null;
  if (input.type === "key")
    return {
      type: "key",
      key: input.key,
      mods: ORDER.filter((m) => mods.includes(m) || input.mods.includes(m)),
    };
  if (input.type !== "text" || !oneKey(input.text)) return null;
  const shift = mods.includes("shift");
  const key = shift ? input.text.toUpperCase() : input.text.toLowerCase();
  // Shift and a letter is that letter, typed
  if (shift && mods.length === 1) return { type: "text", text: key };
  return { type: "key", key, mods: ORDER.filter((m) => mods.includes(m)) };
}
