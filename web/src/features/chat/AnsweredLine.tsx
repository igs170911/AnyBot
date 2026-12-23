import { MessageCircleQuestionMark } from "lucide-react";
import { t, useT } from "../../i18n";
import type { StepLine } from "../../lib/chatTypes";
import { codedText } from "../../lib/codedText";

/** How the result of an answered `ask_user` starts (`words::answered` in crates/tools), before the answer itself. */
const ANSWERED = "\u4f7f\u7528\u8005\u56de\u7b54\uff1a";

/** What the Bot asked in this turn and what the person said to it. */
export function answers(steps: StepLine[] | undefined) {
  return (steps ?? []).flatMap((s) => {
    if (s.name !== "ask_user" || !s.result?.startsWith(ANSWERED)) return [];
    const question = (s.args as { question?: unknown } | undefined)?.question;
    return [
      {
        id: s.id,
        question: typeof question === "string" ? codedText(question) : "",
        answer: codedText(s.result.slice(ANSWERED.length)),
      },
    ];
  });
}

/** The answer stays in sight once the card is gone: it is part of what was said, not of how it was made. */
export function AnsweredLine({ steps }: { steps: StepLine[] | undefined }) {
  useT();
  const all = answers(steps);
  if (all.length === 0) return null;
  return (
    <ul className="answered" aria-label={t("chat.steps.answeredLabel")}>
      {all.map((a) => (
        <li key={a.id}>
          <MessageCircleQuestionMark
            className="answered-icon"
            size={14}
            aria-hidden="true"
          />
          <span>
            {a.question} <b>{t("chat.steps.answered", { text: a.answer })}</b>
          </span>
        </li>
      ))}
    </ul>
  );
}
