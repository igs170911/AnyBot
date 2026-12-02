import { ChevronRight } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../i18n";
import { Markdown } from "../../ui/markdown/Markdown";
import "./loop.css";

/** 「較早的對話已整理成摘要」: closed until opened; the words are still in the log. */
export function SummaryBox({ text, seq }: { text: string; seq: number }) {
  useT();
  const [open, setOpen] = useState(false);
  return (
    <div className="sum-box" data-seq={seq} data-open={open}>
      <button
        type="button"
        className="sum-head"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <ChevronRight size={14} />
        {t("chat.msg.summary")}
      </button>
      {open ? (
        <div className="sum-text">
          <Markdown text={text} />
        </div>
      ) : null}
    </div>
  );
}
