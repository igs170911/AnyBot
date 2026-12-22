import { useEffect, useRef, useState } from "react";
import { t } from "../i18n";
import { ApiError } from "../lib/api";
import { memoryApi, type NoteDetail } from "../lib/memoryApi";
import { go } from "../lib/router";
import { reasonOf, toast } from "./toastStore";

type Read = Pick<NoteDetail["note"], "body" | "revision">;

export type NoteEditing = {
  /** What is being typed; null while nobody is editing. */
  text: string | null;
  /** The text somebody else saved meanwhile: 「儲存」 then means saving over it. */
  latest: string | null;
  busy: boolean;
  start: (note: Read) => void;
  type: (text: string) => void;
  stop: () => void;
  save: () => Promise<void>;
  /** The box was left: saves what changed, or just ends the editing. */
  leave: () => void;
};

/** Words that could not be saved before their page was gone, by note. */
const kept = new Map<
  number,
  { text: string; latest: string | null; seen?: number }
>();

/**
 * Editing the text of a note without covering somebody else's change: a save
 * says which version it started from. When the note has moved on, the words
 * typed stay, `latest` is the other text, and the next save goes over that one
 * version only (INV-note-3).
 *
 * `auto` is for a page without a save button: going away saves too, and words
 * that could not be saved are there again when the note is opened next.
 */
export function useNoteEdit(
  id: number,
  onSaved: () => void,
  { auto = false } = {},
): NoteEditing {
  const [back] = useState(() => (auto ? kept.get(id) : undefined));
  const [text, setText] = useState<string | null>(back?.text ?? null);
  const [latest, setLatest] = useState<string | null>(back?.latest ?? null);
  const [busy, setBusy] = useState(false);
  const sending = useRef(false);
  /** The version the person has seen: where they started, or the other text they were told about. */
  const seen = useRef<number | undefined>(back?.seen);
  /** The text it started from: unchanged, there is nothing to save. */
  const first = useRef<string | null>(null);
  const gone = useRef(false);
  const typed = useRef(text);
  typed.current = text;

  const stop = () => {
    if (auto) kept.delete(id);
    typed.current = null;
    setText(null);
    setLatest(null);
  };
  /** Whether the note now says `body`; false when somebody else's text is in the way. */
  const write = async (body: string): Promise<boolean> => {
    try {
      await memoryApi.update(id, { body, expected_revision: seen.current });
      return true;
    } catch (e) {
      const moved =
        e instanceof ApiError && e.status === 409 && e.code !== "note_taken";
      if (!moved) throw e;
    }
    const { note } = await memoryApi.note(id);
    // an earlier try got there, only its answer was lost
    if (note.body === body) return true;
    seen.current = note.revision;
    setLatest(note.body);
    if (gone.current) {
      kept.set(id, { text: body, latest: note.body, seen: note.revision });
      toast.waiting(t("memory.conflict.left"), () => go(`#/memory/${id}`));
    }
    return false;
  };
  const save = async () => {
    const body = typed.current;
    if (body === null || sending.current) return;
    sending.current = true;
    // on their way: kept again only when that fails
    if (auto) kept.delete(id);
    setBusy(true);
    try {
      if (await write(body)) {
        toast.saved();
        stop();
        onSaved();
      }
    } catch (e) {
      if (gone.current)
        kept.set(id, { text: body, latest: null, seen: seen.current });
      toast.failed(reasonOf(e), () => void again.current());
    }
    sending.current = false;
    setBusy(false);
  };
  const again = useRef(save);
  again.current = save;
  const leave = () => {
    // with two texts to choose from, only the person can say which one stays
    if (typed.current === null || latest !== null) return;
    if (typed.current === first.current) stop();
    else void save();
  };
  const left = useRef(() => {});
  left.current = () => {
    if (typed.current !== null && latest !== null)
      kept.set(id, { text: typed.current, latest, seen: seen.current });
    else leave();
  };
  useEffect(() => {
    gone.current = false;
    return () => {
      gone.current = true;
      if (auto) left.current();
    };
  }, [auto]);
  return {
    text,
    latest,
    busy,
    start: (note) => {
      seen.current = note.revision;
      first.current = note.body;
      setLatest(null);
      setText(note.body);
    },
    type: setText,
    stop,
    save,
    leave,
  };
}
