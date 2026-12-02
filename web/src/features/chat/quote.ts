/** The text of a message as a Markdown quote, to start a reply with. */
export function asQuote(text: string): string {
  return `${text
    .trim()
    .split("\n")
    .map((l) => (l === "" ? ">" : `> ${l}`))
    .join("\n")}\n\n`;
}

/**
 * A sent reply is stored as the quoted lines first, then what was typed. Split
 * it back so the bubble shows the quote as a small block, like a chat app.
 */
export function splitQuote(text: string): {
  quote: string | null;
  rest: string;
} {
  const lines = text.split("\n");
  let n = 0;
  while (n < lines.length && lines[n]?.startsWith(">")) n++;
  if (n === 0) return { quote: null, rest: text };
  const quote = lines
    .slice(0, n)
    .map((l) => l.replace(/^>\s?/, ""))
    .join("\n")
    .trim();
  return { quote: quote || null, rest: lines.slice(n).join("\n").trim() };
}
