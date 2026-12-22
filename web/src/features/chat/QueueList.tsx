import { t, useT } from "../../i18n";
import { RowButton } from "../../ui/RowButton";
import type { ChatState } from "./chatModel";

/** The messages waiting for the running turn: each can go in at once or be taken back. */
export function QueueList(props: {
  queue: ChatState["queue"];
  botName: string;
  promote: (seq: number) => void;
  cancel: (seq: number) => void;
}) {
  useT();
  return props.queue.map((q) => (
    <p key={q.seq} className="queued" data-queued={q.seq}>
      <span className="q-text">
        {t("chat.status.queuedText", { text: q.text, bot: props.botName })}
      </span>
      <RowButton onClick={() => props.promote(q.seq)}>
        {t("chat.composer.interject")}
      </RowButton>
      <RowButton onClick={() => props.cancel(q.seq)}>
        {t("chat.status.cancel")}
      </RowButton>
    </p>
  ));
}
