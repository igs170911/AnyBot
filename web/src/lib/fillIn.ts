/** Things to say that need a word of the person's own: they go in the box to be finished, not out. */

export type FillIn = {
  /** What a button shows. */
  label: string;
  /** What goes in the box or out. */
  text: string;
  /** The part to type over, or where to go on; null when it can go out as it is. */
  select: { from: number; to: number } | null;
};

/**
 * `【…】` marks an example to type over (it reads well without a change too), and a colon at the
 * end means something has to follow. Everything else is ready to send.
 */
export function fillIn(raw: string): FillIn {
  const from = raw.indexOf("\u3010");
  const to = raw.indexOf("\u3011", from);
  if (from >= 0 && to > from) {
    const text =
      raw.slice(0, from) + raw.slice(from + 1, to) + raw.slice(to + 1);
    return { label: text, text, select: { from, to: to - 1 } };
  }
  if (/[:\uff1a]$/.test(raw)) {
    const text = `${raw}\n`;
    return {
      label: raw.slice(0, -1),
      text,
      select: { from: text.length, to: text.length },
    };
  }
  return { label: raw, text: raw, select: null };
}

/** Puts the caret where the person goes on, once the box shows the new text. */
export function selectIn(
  box: HTMLTextAreaElement | null | undefined,
  { from, to }: { from: number; to: number },
) {
  if (!box) return;
  box.focus();
  box.setSelectionRange(from, to);
}
