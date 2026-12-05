/**
 * The per-device looks besides light and dark (FR-set-10): accent colour,
 * density and the colour of your own chat bubbles. Each one is a `data-*`
 * attribute on `<html>`; `looks.css` turns it into the theme variables.
 */
export const ACCENTS = [
  "clay",
  "indigo",
  "moss",
  "teal",
  "rose",
  "amber",
  "slate",
  "ink",
] as const;

export const LOOKS = {
  accent: { key: "appearance.accent", options: ACCENTS },
  density: { key: "appearance.density", options: ["loose", "compact"] },
  chat: { key: "appearance.chat", options: ["quiet", "bot"] },
} as const;

export type LookName = keyof typeof LOOKS;
export type LookValue<N extends LookName> =
  (typeof LOOKS)[N]["options"][number];

/** The value to use for `name`: `raw` when it is one of the options, else the first (the default). */
export function lookValue<N extends LookName>(
  name: N,
  raw: unknown,
): LookValue<N> {
  const options: readonly string[] = LOOKS[name].options;
  return (options.includes(String(raw)) ? raw : options[0]) as LookValue<N>;
}

/** Put a look on the page at once. */
export function applyLook<N extends LookName>(name: N, raw: unknown) {
  document.documentElement.dataset[name] = lookValue(name, raw);
}
