import type { Paragraph, PhrasingContent, Root } from "mdast";

// Keep short answers as written. Break long prose only between complete sentences.
// Inline Markdown is atomic: never split a link, emphasis, formula or code span.
const compact = { min: 110, target: 52, tail: 28 };
const spaced = { min: 300, target: 150, tail: 75 };
const ends = /[。！？!?]+[」』”’）】》)]*|\.(?=\s+[A-Z])/gu;

function size(node: PhrasingContent): number {
  if ("value" in node) return node.value.length;
  if ("children" in node)
    return node.children.reduce((n, child) => n + size(child), 0);
  return 0;
}

function paragraphs(block: Paragraph): Paragraph[] {
  const total = block.children.reduce((n, child) => n + size(child), 0);
  if (total < compact.min) return [block];
  const limits = block.children.some(
    (node) => node.type === "text" && /[。！？]/u.test(node.value),
  )
    ? compact
    : spaced;
  if (total < limits.min) return [block];
  const result: Paragraph[] = [];
  let line: PhrasingContent[] = [];
  let offset = 0;
  let start = 0;
  for (const node of block.children) {
    if (node.type !== "text") {
      line.push(node);
      offset += size(node);
      continue;
    }
    let from = 0;
    for (const match of node.value.matchAll(ends)) {
      const end = match.index + match[0].length;
      const at = offset + end;
      if (at - start < limits.target || total - at < limits.tail) continue;
      line.push({ type: "text", value: node.value.slice(from, end) });
      result.push({ type: "paragraph", children: line });
      line = [];
      start = at;
      from = end;
    }
    if (!from) line.push(node);
    else if (from < node.value.length)
      line.push({ type: "text", value: node.value.slice(from) });
    offset += node.value.length;
  }
  if (!result.length) return [block];
  result.push({ type: "paragraph", children: line });
  return result;
}

/** Display only. Leave nested structures, including lists and block quotes, alone. */
export function remarkReading() {
  return (root: Root) => {
    root.children = root.children.flatMap<Root["children"][number]>((block) =>
      block.type === "paragraph" ? paragraphs(block) : [block],
    );
  };
}
