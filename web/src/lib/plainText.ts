/** Turns Markdown into a one-line plain preview (for lists and the rail). */
export function plainText(md: string): string {
  return md
    .replace(/```[\s\S]*?(```|$)/g, " 程式碼 ")
    .replace(/~~~[\s\S]*?(~~~|$)/g, " 程式碼 ")
    .replace(/!\[[^\]]*\]\([^)]*\)/g, "圖片")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/`([^`]*)`/g, "$1")
    .replace(/^\s{0,3}(#{1,6}|>|[-*+]|\d+\.)\s+/gm, "")
    .replace(/^\s*\|?[\s:|-]+\|[\s:|-]*$/gm, "")
    .replace(/[|]/g, " ")
    .replace(/(\*\*|__|\*|_|~~)/g, "")
    .replace(/\s+/g, " ")
    .trim();
}
