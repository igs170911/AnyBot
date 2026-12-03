/** Which viewer draws a fenced block: the interactive ones, or mermaid for the rest. */
export type DiagramKind = "mindmap" | "flow" | "chart" | "mermaid";

/** The first line that says what a mermaid block is (front matter, `%%` lines skipped). */
export function mermaidHead(code: string): string {
  const lines = code.split("\n");
  let i = 0;
  if (lines[0]?.trim() === "---") {
    i = lines.findIndex((l, n) => n > 0 && l.trim() === "---") + 1;
  }
  for (; i < lines.length; i++) {
    const line = lines[i]?.trim() ?? "";
    if (line && !line.startsWith("%%")) return line;
  }
  return "";
}

/** The viewer for a fenced block, or null when it is ordinary code. */
export function diagramKind(
  lang: string | undefined,
  code: string,
): DiagramKind | null {
  if (lang === "markmap") return "mindmap";
  if (lang === "chart" || lang === "echarts") return "chart";
  if (lang !== "mermaid") return null;
  const head = mermaidHead(code);
  if (/^mindmap\b/.test(head)) return "mindmap";
  if (/^(flowchart|graph)\b/.test(head)) return "flow";
  if (/^(pie|xychart(-beta)?)\b/.test(head)) return "chart";
  return "mermaid";
}
