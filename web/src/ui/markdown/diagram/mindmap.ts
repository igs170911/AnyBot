/** A mermaid `mindmap` written as the Markdown outline markmap reads. */

const SHAPES: [RegExp, number][] = [
  [/^\(\((.*)\)\)$/, 1],
  [/^\)\)(.*)\(\($/, 1],
  [/^\{\{(.*)\}\}$/, 1],
  [/^\[(.*)\]$/, 1],
  [/^\((.*)\)$/, 1],
  [/^\)(.*)\($/, 1],
];

/** A node's words: the id and shape brackets dropped, quotes and backticks unwrapped. */
export function mindmapLabel(raw: string): string {
  let text = raw.replace(/:::.*$/, "").trim();
  const shaped = /^[^\s([{)]*([([{)].*)$/.exec(text);
  if (shaped?.[1]) {
    for (const [re, group] of SHAPES) {
      const m = re.exec(shaped[1]);
      if (m) {
        text = m[group] ?? "";
        break;
      }
    }
  }
  text = text.trim();
  const quoted = /^"(.*)"$/.exec(text);
  if (quoted) text = quoted[1] ?? "";
  const ticked = /^`(.*)`$/s.exec(text.trim());
  if (ticked) text = ticked[1] ?? "";
  return text.replace(/<br\s*\/?>/gi, " ").trim();
}

/** The outline: the root as a heading, every other node a list item nested by indent. */
export function mindmapToOutline(code: string): string {
  const lines = code.split("\n");
  const start = lines.findIndex((l) => /^\s*mindmap\b/.test(l));
  const stack: number[] = [];
  const out: string[] = [];
  for (const line of lines.slice(start + 1)) {
    const body = line.trim();
    if (!body || body.startsWith("%%") || body.startsWith("::")) continue;
    const indent = line.length - line.trimStart().length;
    while (stack.length && (stack[stack.length - 1] ?? 0) >= indent)
      stack.pop();
    const label = mindmapLabel(body);
    if (!out.length) {
      out.push(`# ${label}`, "");
      stack.push(indent);
      continue;
    }
    const depth = Math.max(0, stack.length - 1);
    out.push(`${"  ".repeat(depth)}- ${label}`);
    stack.push(indent);
  }
  return out.join("\n");
}
