import { t } from "../../i18n";
import type {
  AttachmentInfo,
  BotItem,
  ChatItem,
  MemoryUse,
} from "../../lib/api";
import { codedText } from "../../lib/codedText";
import { closeSteps, resumeOf } from "./loopState";

export type Body = Record<string, unknown>;

/** The files an event body lists, if any. */
export const filesOf = (b: Body): AttachmentInfo[] =>
  Array.isArray(b.attachments) ? (b.attachments as AttachmentInfo[]) : [];

/** The memory chunks a `memory.carried` body lists, if any. */
export const memoryOf = (b: Body): MemoryUse[] =>
  Array.isArray(b.items) ? (b.items as MemoryUse[]) : [];

export const str = (v: unknown) => (typeof v === "string" ? v : "");
export const num = (v: unknown) => (typeof v === "number" ? v : null);

export function mapTurn(
  items: ChatItem[],
  turn: number | null,
  f: (b: Extract<ChatItem, { kind: "bot" }>) => ChatItem,
): ChatItem[] {
  return items.map((i) => (i.kind === "bot" && i.turn_id === turn ? f(i) : i));
}

export function switchNote(b: Body): string {
  const name = (side: unknown) => {
    const m = (side ?? {}) as Body;
    return str(m.label) || str(m.model) || "?";
  };
  return t("chat.status.switched", {
    to: name(b.to),
    from: name(b.from),
    reason: codedText(str(b.reason)),
  });
}

export function turnEnded(
  item: Extract<ChatItem, { kind: "bot" }>,
  b: Body,
  seq: number,
): ChatItem {
  const reason = str(b.reason);
  const usage = (b.usage ?? {}) as Body;
  const status =
    reason === "failed"
      ? "failed"
      : reason === "stopped"
        ? "stopped"
        : reason === "interrupted"
          ? "interrupted"
          : "done";
  return {
    ...item,
    status,
    card: null,
    steps: closeSteps(item.steps),
    resume: resumeOf(b),
    end_seq: seq,
    duration_ms: num(b.duration_ms),
    input: num(usage.input),
    output: num(usage.output),
    model: str(b.model) || item.model,
    error:
      status === "failed"
        ? { kind: str(b.error_kind) || null, message: str(b.message) }
        : null,
  };
}

/**
 * Add the turn that starts. One that regenerates an answer takes its place;
 * the old answer (and its older versions) become its versions.
 */
export function startTurn(
  items: ChatItem[],
  regenerates: number | null,
  started: BotItem,
): ChatItem[] {
  const at = items.findIndex(
    (i) => i.kind === "bot" && i.turn_id === regenerates,
  );
  const old = items[at];
  if (regenerates === null || old?.kind !== "bot") return [...items, started];
  const dropped = old.status === "failed" && old.text === "";
  const versions = [
    ...old.versions,
    ...(dropped ? [] : [{ ...old, versions: [] }]),
  ];
  return items.map((i, n) => (n === at ? { ...started, versions } : i));
}

/** In a group round another member answers right after this turn, so the chat stays busy. */
export function moreToCome(items: ChatItem[], turn: number | null): boolean {
  const t = items.find((i) => i.kind === "bot" && i.turn_id === turn);
  if (t?.kind !== "bot" || t.status === "stopped") return false;
  return t.nth !== null && t.total !== null && t.nth < t.total;
}
