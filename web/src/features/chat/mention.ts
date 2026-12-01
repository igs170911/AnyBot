/** An `@` being typed just before the caret: where it starts and what follows it. */
export type MentionQuery = { start: number; query: string };

/** The `@name` token the caret is inside or right after, if any. */
export function mentionQuery(text: string, caret: number): MentionQuery | null {
  const before = text.slice(0, caret);
  const m = /(^|\s)@([^\s@]*)$/.exec(before);
  if (!m) return null;
  const query = m[2] ?? "";
  return { start: caret - query.length - 1, query };
}

/** Members whose name contains what was typed after the `@`. */
export function matchMembers<T extends { name: string }>(
  members: T[],
  query: string,
): T[] {
  const q = query.toLowerCase();
  return members.filter((m) => m.name.toLowerCase().includes(q));
}

/** Replace the `@query` token with `@name ` and say where the caret goes. */
export function applyMention(
  text: string,
  caret: number,
  at: MentionQuery,
  name: string,
): { text: string; caret: number } {
  const insert = `@${name} `;
  return {
    text: text.slice(0, at.start) + insert + text.slice(caret),
    caret: at.start + insert.length,
  };
}
