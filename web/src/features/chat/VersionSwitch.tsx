import { ChevronLeft, ChevronRight } from "lucide-react";
import { t, useT } from "../../i18n";
import { RowButton } from "../../ui/RowButton";

/** The "‹ 1/2 ›" under an answer that was written again; `at` counts from 0. */
export function VersionSwitch(props: {
  at: number;
  total: number;
  pick: (n: number) => void;
}) {
  useT();
  const { at, total, pick } = props;
  return (
    <span className="versions">
      <RowButton
        aria-label={t("chat.reply.prev")}
        disabled={at === 0}
        onClick={() => pick(at - 1)}
      >
        <ChevronLeft size={14} />
      </RowButton>
      <span aria-live="polite">
        {at + 1}/{total}
      </span>
      <RowButton
        aria-label={t("chat.reply.next")}
        disabled={at === total - 1}
        onClick={() => pick(at + 1)}
      >
        <ChevronRight size={14} />
      </RowButton>
    </span>
  );
}
