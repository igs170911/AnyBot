import type { Element, ElementContent, Root } from "hast";

/** More than this in a point is read, not glanced at: the points take the whole width, one under another. */
const LONG = 90;
/** What stands between the bold name of a point and its words. */
const MARK = /^\s*[：:—–-]+\s*/;

const isElement = (n: ElementContent | undefined, tag?: string): n is Element =>
  n?.type === "element" && (tag === undefined || n.tagName === tag);

const size = (n: ElementContent): number =>
  n.type === "text"
    ? n.value.length
    : n.type === "element"
      ? n.children.reduce((sum, c) => sum + size(c), 0)
      : 0;

const blank = (n: ElementContent) => n.type === "text" && !n.value.trim();

/** The parts of `**name**: words`, or null when the item is anything else (nested lists and blocks stay a list). */
function pointOf(
  li: Element,
): { name: Element; words: ElementContent[] } | null {
  let kids = li.children.filter((c) => !blank(c));
  const only = kids[0];
  if (kids.length === 1 && isElement(only, "p"))
    kids = only.children.filter((c, i) => i > 0 || !blank(c));
  const [name, ...rest] = kids;
  if (!isElement(name, "strong")) return null;
  const block = /^(p|ul|ol|pre|table|blockquote|div|h\d|img)$/;
  if (rest.some((c) => isElement(c) && block.test(c.tagName))) return null;
  const last = name.children.at(-1);
  const inside = last?.type === "text" && /[：:]\s*$/.test(last.value);
  const first = rest[0];
  const outside = first?.type === "text" && MARK.test(first.value);
  if (!inside && !outside) return null;
  const words = rest.map((c, i) =>
    i === 0 && c.type === "text"
      ? { ...c, value: c.value.replace(MARK, "") }
      : c,
  );
  if (!words.some((c) => size(c) > 0)) return null;
  const said = name.children.map((c, i) =>
    i === name.children.length - 1 && c.type === "text"
      ? { ...c, value: c.value.replace(/[：:]\s*$/, "") }
      : c,
  );
  return { name: { ...name, children: said }, words };
}

/**
 * A list whose every item is 「**name**: words」 becomes cards (`md-points`): the name on a line of its own, two in
 * a row while they are short. Models write such lists all the time, so an answer is laid out without a word more
 * from them. Any other list stays as it is written.
 */
export function rehypePoints() {
  const visit = (node: Root | Element) => {
    for (const child of node.children) {
      if (child.type !== "element") continue;
      visit(child);
      if (child.tagName !== "ul" && child.tagName !== "ol") continue;
      const items = child.children.filter((c): c is Element =>
        isElement(c as ElementContent, "li"),
      );
      if (items.length < 2) continue;
      const points = items.map(pointOf);
      if (points.some((p) => p === null)) continue;
      const long = items.some((li) => size(li) > LONG);
      child.properties.className = long ? ["md-points", "long"] : ["md-points"];
      items.forEach((li, i) => {
        const point = points[i];
        if (!point) return;
        li.children = [
          point.name,
          {
            type: "element",
            tagName: "span",
            properties: {},
            children: point.words,
          },
        ];
      });
    }
  };
  return (tree: Root) => visit(tree);
}
