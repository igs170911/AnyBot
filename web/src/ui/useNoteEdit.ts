import { useRef, useState } from "react";
import { ApiError } from "../lib/api";
import { memoryApi, type NoteDetail } from "../lib/memoryApi";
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
};

/**
 * Editing the text of a note without covering somebody else's change: a save
 * says which version it started from. When the note has moved on, the words
 * typed stay, `latest` is the other text, and the next save goes over that one
 * version only (INV-note-3).
 */
export function useNoteEdit(id: number, onSaved: () => void): NoteEditing {
  const [text, setText] = useState<string | null>(null);
  const [latest, setLatest] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const sending = useRef(false);
  /** The version the person has seen: where they started, or the other text they were told about. */
  const seen = useRef<number | undefined>(undefined);
  const typed = useRef(text);
  typed.current = text;

  const stop = () => {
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
    return false;
  };
  const save = async () => {
    const body = typed.current;
    if (body === null || sending.current) return;
    sending.current = true;
    setBusy(true);
    try {
      if (await write(body)) {
        toast.saved();
        stop();
        onSaved();
      }
    } catch (e) {
      toast.failed(reasonOf(e), () => void again.current());
    }
    sending.current = false;
    setBusy(false);
  };
  const again = useRef(save);
  again.current = save;
  return {
    text,
    latest,
    busy,
    start: (note) => {
      seen.current = note.revision;
      setLatest(null);
      setText(note.body);
    },
    type: setText,
    stop,
    save,
  };
}
