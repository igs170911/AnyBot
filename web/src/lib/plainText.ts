import { t } from "../i18n";

/** A code fence: its content is kept (`keepCode`) or named "程式碼". */
function fences(md: string, keepCode: boolean): string {
  const to = keepCode ? "\n$1\n" : ` ${t("lib.plainCode")} `;
  return md
    .replace(/```[^\n]*\n?([\s\S]*?)(```|$)/g, to)
    .replace(/~~~[^\n]*\n?([\s\S]*?)(~~~|$)/g, to);
}

function strip(md: string, keepCode = false): string {
  return fences(md, keepCode)
    .replace(/!\[[^\]]*\]\([^)]*\)/g, t("lib.plainImage"))
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/`([^`]*)`/g, "$1")
    .replace(/^[ \t]{0,3}(#{1,6}|>|[-*+]|\d+\.)[ \t]+/gm, "")
    .replace(/^[ \t]*\|?[ \t:|-]+\|[ \t:|-]*$/gm, "")
    .replace(/[|]/g, " ")
    .replace(/(\*\*|__|\*|_|~~)/g, "");
}

/** Turns Markdown into a one-line plain preview (for lists and the rail). */
export function plainText(md: string): string {
  return strip(md).replace(/\s+/g, " ").trim();
}

/** Turns Markdown into plain text that keeps its lines (for "copy as plain text"). */
export function plainLines(md: string): string {
  return strip(md, true)
    .split("\n")
    .map((l) => l.replace(/[ \t]+/g, " ").trim())
    .join("\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}
