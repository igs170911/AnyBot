/** The title of a note typed as one sentence: its first line, at most 40 characters. */
export function titleOf(text: string): string {
  const line = text.trim().split("\n")[0] ?? "";
  return [...line.trim()].slice(0, 40).join("");
}
