/**
 * Models occasionally emit `<ab-*>` widget-kit custom elements directly in
 * Markdown prose instead of wrapping them inside a fenced ```` ```widget ````
 * block. Because Markdown rendering never executes raw HTML, those tags would
 * otherwise appear as literal text. This pass wraps loose `<ab-*>` runs outside
 * fenced/inline code into ```` ```widget ```` blocks so both new and historical
 * replies render cleanly.
 */

const FENCE_OPEN = /^\s*(`{3,}|~{3,})/;
const AB_OPEN = /^<ab-([a-z][a-z0-9-]*)(?=[\s>/])[^>]*>/i;

function findClosingTag(text: string, from: number, tag: string): number {
  const escaped = tag.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const token = new RegExp(
    `<ab-${escaped}(?=[\\s>/])[^>]*>|</ab-${escaped}\\s*>`,
    "gi",
  );
  token.lastIndex = from;
  let depth = 1;
  let match = token.exec(text);
  while (match !== null) {
    const raw = match[0];
    if (raw.startsWith("</")) {
      depth--;
      if (depth === 0) return token.lastIndex;
    } else if (!raw.endsWith("/>")) {
      depth++;
    }
    match = token.exec(text);
  }
  return -1;
}

function consumeLooseRun(text: string, start: number): number {
  let cursor = start;
  let end = -1;
  while (cursor < text.length) {
    const rest = text.slice(cursor);
    const m = AB_OPEN.exec(rest);
    if (!m) break;
    const tag = m[1] ?? "";
    const afterOpen = cursor + m[0].length;
    const closeEnd = m[0].endsWith("/>")
      ? afterOpen
      : findClosingTag(text, afterOpen, tag);
    if (closeEnd === -1) break;
    end = closeEnd;
    cursor = closeEnd;
    while (cursor < text.length && /\s/.test(text[cursor] ?? "")) {
      cursor++;
    }
  }
  return end;
}

function wrapSegment(segment: string): string {
  if (!segment.includes("<ab-")) return segment;
  let out = "";
  let i = 0;
  while (i < segment.length) {
    const ch = segment[i];
    // Preserve inline code spans (`...`).
    if (ch === "`") {
      let ticks = 0;
      while (i + ticks < segment.length && segment[i + ticks] === "`") ticks++;
      const close = segment.indexOf("`".repeat(ticks), i + ticks);
      if (close === -1) {
        out += segment.slice(i);
        break;
      }
      out += segment.slice(i, close + ticks);
      i = close + ticks;
      continue;
    }
    if (ch === "<" && segment.slice(i, i + 4).toLowerCase() === "<ab-") {
      const end = consumeLooseRun(segment, i);
      if (end !== -1) {
        const html = segment.slice(i, end).trim();
        const prefix = out.length === 0 || out.endsWith("\n\n") ? "" : "\n\n";
        const suffix =
          end >= segment.length || segment.slice(end).startsWith("\n\n")
            ? ""
            : "\n\n";
        out += `${prefix}\`\`\`widget\n${html}\n\`\`\`${suffix}`;
        i = end;
        continue;
      }
    }
    out += ch;
    i++;
  }
  return out;
}

/** Wrap loose `<ab-*>` widget-kit elements outside code fences into ```widget blocks. */
export function wrapLooseWidgets(text: string): string {
  if (!text.includes("<ab-")) return text;
  const lines = text.split("\n");
  const out: string[] = [];
  let plain: string[] = [];
  let fenceChar = "";
  let fenceLen = 0;

  const flushPlain = () => {
    if (plain.length === 0) return;
    out.push(wrapSegment(plain.join("\n")));
    plain = [];
  };

  for (const line of lines) {
    if (!fenceChar) {
      const m = FENCE_OPEN.exec(line);
      if (m?.[1]) {
        flushPlain();
        fenceChar = m[1][0] ?? "`";
        fenceLen = m[1].length;
        out.push(line);
        continue;
      }
      plain.push(line);
    } else {
      out.push(line);
      const trimmed = line.trim();
      if (
        trimmed.length >= fenceLen &&
        [...trimmed].every((c) => c === fenceChar)
      ) {
        fenceChar = "";
        fenceLen = 0;
      }
    }
  }
  flushPlain();
  return out.join("\n");
}
