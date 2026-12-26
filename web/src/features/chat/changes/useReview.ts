import { useCallback, useEffect, useRef, useState } from "react";
import { t } from "../../../i18n";
import { changesApi, type ReviewMark } from "../../../lib/api/changes";
import { onServerEvent } from "../../../lib/eventStream";
import { reasonOf, toast } from "../../../ui/toastStore";
import { notesOf, putNote } from "./notes";

/** What `/review` marked on the changes of a conversation, and what the person does with it. */
export function useReview(threadId: number) {
  const [marks, setMarks] = useState<ReviewMark[]>([]);
  // only the newest request may say what is shown
  const ticket = useRef(0);
  const read = useCallback(() => {
    const mine = ++ticket.current;
    changesApi
      .review(threadId)
      .then((m) => mine === ticket.current && setMarks(m))
      // the changes say themselves why they cannot be read
      .catch(() => undefined);
  }, [threadId]);
  useEffect(() => {
    setMarks([]);
    read();
    const off = onServerEvent((ev) => {
      if (ev.thread_id === threadId && ev.kind.startsWith("review.")) read();
    });
    return () => {
      ticket.current++;
      off();
    };
  }, [threadId, read]);

  /** Not shown any more, on no device. */
  const drop = useCallback(
    (gone: ReviewMark[]) => {
      setMarks((all) => all.filter((m) => !gone.includes(m)));
      Promise.all(gone.map((m) => changesApi.dropMark(threadId, m.seq))).catch(
        (e) => {
          toast.problem(t("changes.markFailed", { why: reasonOf(e) }));
          read();
        },
      );
    },
    [threadId, read],
  );
  /** They become notes to the Bot, after what the person wrote on the same line. */
  const accept = useCallback(
    (wanted: ReviewMark[]) => {
      for (const { path, gone, no, code, text } of wanted) {
        const own = notesOf(threadId).find(
          (n) =>
            n.path === path &&
            n.gone === gone &&
            n.no === no &&
            n.code === code,
        );
        putNote(threadId, {
          path,
          gone,
          no,
          code,
          text: own ? `${own.text}\n${text}` : text,
        });
      }
      drop(wanted);
    },
    [threadId, drop],
  );
  return { marks, accept, drop };
}

export type Review = ReturnType<typeof useReview>;
