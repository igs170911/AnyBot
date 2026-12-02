/** The text of a message as a Markdown quote, to start a reply with. */
export function asQuote(text: string): string {
  return `${text
    .trim()
    .split("\n")
    .map((l) => (l === "" ? ">" : `> ${l}`))
    .join("\n")}\n\n`;
}
