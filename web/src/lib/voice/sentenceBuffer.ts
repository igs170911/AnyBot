/**
 * Splits streaming LLM text deltas into clean, natural short sentences for
 * immediate browser speech synthesis without waiting for the full reply.
 */

const CJK_BREAK = /[。！？；\n]/;
const LATIN_BREAK = /[.!?](?=\s)/;
/** Minimum characters before breaking on a Latin period/exclamation/question. */
const MIN_LATIN_SEGMENT = 8;

/** Strip residual Markdown and URLs so TTS reads natural speech instead of symbols. */
export function cleanForSpeech(raw: string): string {
  return raw
    .replace(/```[\s\S]*?(```|$)/g, " ")
    .replace(/~~~[\s\S]*?(~~~|$)/g, " ")
    .replace(/!\[[^\]]*\]\([^)]*\)/g, " ")
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/https?:\/\/\S+/g, " ")
    .replace(/`([^`]*)`/g, "$1")
    .replace(/^[ \t]{0,3}(#{1,6}|>|[-*+]|\d+\.)[ \t]+/gm, "")
    .replace(/^[ \t]*\|?[ \t:|-]+\|[ \t:|-]*$/gm, " ")
    .replace(/[|]/g, " ")
    .replace(/(\*\*|__|\*|_|~~)/g, "")
    .replace(/\s+/g, " ")
    .trim();
}

function findBreakIndex(buf: string): number {
  const cjk = CJK_BREAK.exec(buf);
  const cjkAt = cjk ? cjk.index + 1 : -1;

  let latinAt = -1;
  const re = new RegExp(LATIN_BREAK.source, "g");
  for (let m = re.exec(buf); m !== null; m = re.exec(buf)) {
    const idx = m.index;
    const prev = idx > 0 ? buf[idx - 1] : "";
    const next = idx + 1 < buf.length ? buf[idx + 1] : "";
    // Avoid splitting decimals like "3.14" or very short abbreviations like "Dr. "
    if (buf[idx] === "." && /\d/.test(prev) && /\d/.test(next)) continue;
    if (idx + 1 < MIN_LATIN_SEGMENT) continue;
    latinAt = idx + 1;
    break;
  }

  if (cjkAt === -1) return latinAt;
  if (latinAt === -1) return cjkAt;
  return Math.min(cjkAt, latinAt);
}

/**
 * Incremental sentence splitter for SSE `text.delta` streams.
 * Skips fenced code blocks so raw code is not read aloud character-by-character.
 */
export class SentenceBuffer {
  private buf = "";
  private inFence = false;
  private fenceCarry = "";

  push(delta: string): string[] {
    if (!delta) return [];
    const text = this.stripFences(delta);
    if (!text) return [];
    this.buf += text;
    return this.drain(false);
  }

  flush(): string[] {
    if (this.fenceCarry && !this.inFence) {
      this.buf += this.fenceCarry;
    }
    this.fenceCarry = "";
    return this.drain(true);
  }

  reset(): void {
    this.buf = "";
    this.inFence = false;
    this.fenceCarry = "";
  }

  private stripFences(chunk: string): string {
    const combined = this.fenceCarry + chunk;
    this.fenceCarry = "";
    let out = "";
    let i = 0;
    while (i < combined.length) {
      if (combined.startsWith("```", i) || combined.startsWith("~~~", i)) {
        this.inFence = !this.inFence;
        i += 3;
        if (this.inFence) {
          // Skip optional language tag on the opening fence line
          const nl = combined.indexOf("\n", i);
          if (nl === -1) return out;
          i = nl + 1;
        }
        continue;
      }
      // Hold trailing 1-2 backticks/tildes in case a fence spans two deltas
      if (
        i >= combined.length - 2 &&
        (combined[i] === "`" || combined[i] === "~")
      ) {
        const rest = combined.slice(i);
        if (/^(`{1,2}|~{1,2})$/.test(rest)) {
          this.fenceCarry = rest;
          break;
        }
      }
      if (!this.inFence) out += combined[i];
      i += 1;
    }
    return out;
  }

  private drain(all: boolean): string[] {
    const ready: string[] = [];
    while (true) {
      const cut = findBreakIndex(this.buf);
      if (cut === -1) break;
      const piece = cleanForSpeech(this.buf.slice(0, cut));
      this.buf = this.buf.slice(cut);
      if (piece) ready.push(piece);
    }
    if (all) {
      const rest = cleanForSpeech(this.buf);
      this.buf = "";
      if (rest) ready.push(rest);
    }
    return ready;
  }
}
