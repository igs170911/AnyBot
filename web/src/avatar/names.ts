/** The names of avatar parts, in the current language. */
import { type Key, t } from "../i18n";
import type { Slot } from "./items";

const name = (group: string, id: string): string => {
  const key = `avatar.${group}.${id}` as Key;
  const text = t(key);
  return text === key ? id : text;
};

export const slotLabel = (s: Slot) => name("slot", s);
export const itemLabel = (id: string) => name("item", id);
export const variantLabel = (slot: Slot, i: number) =>
  name("variant", `${slot}${i}`);
export const patternLabel = (kind: string) => name("pattern", kind);
export const eyeLabel = (id: string) => name("eye", id);
export const mouthLabel = (id: string) => name("mouth", id);
export const shapeLabel = (id: string) => name("shape", id);
export const stateName = (s: string) => name("state", s);
export const lookName = (id: string) => name("look", id);
export const paletteLabel = (id: string) => name("palette", id);
