import { useSyncExternalStore } from "react";
import { t } from "../../../i18n";
import type { PatchLine } from "./patch";

/** What the person wants changed at one line, not sent yet. */
export type LineNote = {
  path: string;
  /** Of the file as it was: the line is gone now. */
  gone: boolean;
  no: number;
  /** What the line said when the note was written. */
  code: string;
  text: string;
};

/** The longest piece of a line that is quoted to the Bot. */
const MAX_CODE = 200;
const NONE: LineNote[] = [];

// kept outside the drawer: closing it to look at the chat must not lose them
const byThread = new Map<number, LineNote[]>();
const listeners = new Set<() => void>();

export const notesOf = (threadId: number): LineNote[] =>
  byThread.get(threadId) ?? NONE;

export function setNotes(threadId: number, notes: LineNote[]) {
  if (notes.length > 0) byThread.set(threadId, notes);
  else byThread.delete(threadId);
  for (const l of listeners) l();
}

export function useNotes(threadId: number): LineNote[] {
  return useSyncExternalStore(
    (cb) => {
      listeners.add(cb);
      return () => listeners.delete(cb);
    },
    () => notesOf(threadId),
  );
}

const samePlace = (a: LineNote, b: LineNote) =>
  a.path === b.path && a.gone === b.gone && a.no === b.no && a.code === b.code;

/** Write a note, in the place of the one on the same line; an empty one goes away. */
export function putNote(threadId: number, note: LineNote) {
  const rest = notesOf(threadId).filter((n) => !samePlace(n, note));
  const text = note.text.trim();
  setNotes(threadId, text ? [...rest, { ...note, text }] : rest);
}

/** Whether the note is about this line, as it reads now. */
export const isOn = (n: LineNote, line: PatchLine): boolean =>
  line.kind !== "gap" &&
  n.no === line.no &&
  n.gone === (line.kind === "del") &&
  n.code === line.text;

export const placeOf = (n: Pick<LineNote, "path" | "gone" | "no">): string =>
  n.gone
    ? t("changes.goneLine", { path: n.path, no: n.no })
    : `${n.path}:${n.no}`;

/** The message that asks for all of it: each place, the line as it was seen, and the words. */
export function askFor(notes: LineNote[]): string {
  const sorted = [...notes].sort((a, b) =>
    a.path === b.path ? a.no - b.no : a.path < b.path ? -1 : 1,
  );
  const parts = sorted.map((n, i) => {
    const code = n.code.trim().slice(0, MAX_CODE);
    return [`${i + 1}. ${placeOf(n)}`, code ? `> ${code}` : "", n.text]
      .filter(Boolean)
      .join("\n");
  });
  return [t("changes.ask"), ...parts].join("\n\n");
}
