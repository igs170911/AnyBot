import { MessagesSquare } from "lucide-react";
import { t, useT } from "../../i18n";
import type { StepLine } from "../../lib/chatTypes";
import { BotLink } from "./BotLink";

/**
 * Under an answer: 「問了 @乙」 for each Bot it asked (#449 9.3). The tag opens the conversation of
 * the two Bots, scrolled to this question.
 */
export function AskedLine({ steps }: { steps: StepLine[] | undefined }) {
  useT();
  const asked = (steps ?? []).flatMap((s) =>
    s.detail?.kind === "asked_bot"
      ? [{ id: s.id, d: s.detail, args: s.args }]
      : [],
  );
  if (asked.length === 0) return null;
  return (
    <ul className="asked-line" aria-label={t("chat.steps.askedLabel")}>
      {asked.map(({ id, d, args }) => (
        <li key={id}>
          <MessagesSquare size={13} aria-hidden="true" />
          {t("chat.steps.asked")}
          <BotLink
            id={d.bot_id}
            name={(args as { bot?: string } | undefined)?.bot ?? ""}
            thread={d.thread_id}
            seq={d.seq}
          />
        </li>
      ))}
    </ul>
  );
}
