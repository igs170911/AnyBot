import { type Key, t } from "../../../i18n";
import { zhTW } from "../../../i18n/zh-TW";
import type {
  McpInput,
  McpServer,
  McpStatus,
  McpValue,
} from "../../../lib/api";

/** One row of the environment variables or headers being edited. */
export type Pair = {
  /** Only to tell the rows apart while editing. */
  id: number;
  key: string;
  value: string;
  /** Kept in the vault; the value is then sent once and never shown again. */
  secret: boolean;
  /** The secret already stored for this row, kept while nothing new is typed. */
  ref: number | null;
};

/** Everything the dialog edits. */
export type Draft = {
  name: string;
  transport: "stdio" | "http";
  command: string;
  /** One argument per line. */
  args: string;
  env: Pair[];
  url: string;
  headers: Pair[];
  bots: number[];
};

let nextId = 1;

/** An empty row. */
export function newPair(): Pair {
  return { id: nextId++, key: "", value: "", secret: false, ref: null };
}

/** The rows of a stored table, a secret as a stored reference. */
export function pairsOf(map: Record<string, McpValue>): Pair[] {
  return Object.entries(map).map(([key, v]) =>
    typeof v === "string"
      ? { ...newPair(), key, value: v }
      : { ...newPair(), key, secret: true, ref: v.secret },
  );
}

export function startDraft(s: McpServer | null): Draft {
  return {
    name: s?.name ?? "",
    transport: s?.transport ?? "stdio",
    command: s?.command ?? "",
    args: (s?.args ?? []).join("\n"),
    env: pairsOf(s?.env ?? {}),
    url: s?.url ?? "",
    headers: pairsOf(s?.headers ?? {}),
    bots: s?.bots ?? [],
  };
}

/** The arguments: each non-empty line, one argument. */
export function splitArgs(text: string): string[] {
  return text
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean);
}

/** The ids of the secrets a table refers to. */
export function secretIds(map: Record<string, McpValue>): number[] {
  return Object.values(map).flatMap((v) =>
    typeof v === "string" ? [] : [v.secret],
  );
}

/** What is missing before it can be saved; empty when nothing is. */
export function problem(d: Draft): string {
  if (!/^[A-Za-z0-9_-]+$/.test(d.name.trim())) return "name";
  if (d.transport === "stdio" && d.command.trim() === "") return "command";
  if (d.transport === "http" && !/^https?:\/\/\S+/.test(d.url.trim()))
    return "url";
  const rows = d.transport === "stdio" ? d.env : d.headers;
  const open = rows.some(
    (p) => p.key.trim() !== "" && p.secret && p.ref === null && p.value === "",
  );
  return open ? "secret" : "";
}

/**
 * The table to send: text stays text, a typed secret goes to the vault through
 * `store` (which gives its id), a kept one stays a reference.
 */
export async function resolvePairs(
  rows: Pair[],
  store: (key: string, value: string) => Promise<number>,
): Promise<Record<string, McpValue>> {
  const out: Record<string, McpValue> = {};
  for (const p of rows) {
    const key = p.key.trim();
    if (!key) continue;
    if (!p.secret) out[key] = p.value;
    else if (p.value !== "") out[key] = { secret: await store(key, p.value) };
    else if (p.ref !== null) out[key] = { secret: p.ref };
  }
  return out;
}

/** The setup a draft stands for (only the part of the chosen way; the other is emptied). */
export function inputOf(
  d: Draft,
  env: Record<string, McpValue>,
  headers: Record<string, McpValue>,
  enabled: boolean,
): McpInput {
  const stdio = d.transport === "stdio";
  return {
    name: d.name.trim(),
    transport: d.transport,
    command: stdio ? d.command.trim() : "",
    args: stdio ? splitArgs(d.args) : [],
    env: stdio ? env : {},
    url: stdio ? "" : d.url.trim(),
    headers: stdio ? {} : headers,
    enabled,
  };
}

/** A name for a secret kept for one row, short enough for the vault and not taken. */
export function secretName(server: string, key: string): string {
  const base = t("mcp.dialog.secretName", { server, key }).slice(0, 32);
  return `${base} ${Math.random().toString(36).slice(2, 8)}`;
}

/** Why a server is not working, in the current language. */
export function failText(st: McpStatus): string {
  if (st.code && st.code in zhTW.err)
    return t(`err.${st.code}` as Key, st.params);
  return st.error ?? "";
}
