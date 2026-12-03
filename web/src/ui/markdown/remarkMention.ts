import { type MentionBot, splitMentions } from "../../lib/mentions";

type Node = {
  type: string;
  value?: string;
  url?: string;
  children?: Node[];
};

/** Node types whose text is never turned into mentions. */
const SKIP = new Set([
  "code",
  "inlineCode",
  "link",
  "linkReference",
  "definition",
  "html",
  "math",
  "inlineMath",
]);

/** The address a mention link carries; the `a` renderer turns it into a tag. */
export const MENTION_HREF = "#anybot-mention-";

function walk(node: Node, bots: MentionBot[]) {
  if (!node.children || SKIP.has(node.type)) return;
  const next: Node[] = [];
  for (const child of node.children) {
    if (child.type !== "text" || child.value === undefined) {
      walk(child, bots);
      next.push(child);
      continue;
    }
    for (const part of splitMentions(child.value, bots)) {
      next.push(
        typeof part === "string"
          ? { type: "text", value: part }
          : {
              type: "link",
              url: `${MENTION_HREF}${part.bot.id}`,
              children: [{ type: "text", value: part.text }],
            },
      );
    }
  }
  node.children = next;
}

/** A remark plugin: 「@名字」 of known Bots become links to `#anybot-mention-<id>`. */
export function remarkMention(bots: MentionBot[]) {
  return () => (tree: Node) => {
    if (bots.length > 0) walk(tree, bots);
  };
}
