import { MessageCircleQuestion, SendHorizontal, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { t, useT } from "../../i18n";
import { composing, isEnter } from "../../lib/ime";
import { Button } from "../../ui/Button";
import { ErrorNote } from "../../ui/ErrorNote";
import { IconButton } from "../../ui/IconButton";
import { CopyButton } from "../../ui/markdown/CopyButton";
import { Markdown } from "../../ui/markdown/Markdown";
import { Skeleton } from "../../ui/Skeleton";
import { TextField } from "../../ui/TextField";
import type { ErrorEnv } from "./ErrorCard";
import { describeError } from "./errorPlan";
import type { Aside, Btw } from "./useBtw";
import "./btw.css";

function whyFailed(a: Aside, errors: ErrorEnv): string {
  if (!a.error) return t("chat.err.other");
  const { title, detail } = describeError(a.error, {
    provider: errors.provider(null),
    fallback: null,
  });
  return detail ? `${title} ${detail}` : title;
}

/** One question and what came back. */
function Row(props: {
  a: Aside;
  errors: ErrorEnv;
  retry: () => void;
  onUse: (text: string) => void;
}) {
  const { a } = props;
  return (
    <li className="btw-row">
      <p className="btw-question">{a.question}</p>
      {a.answer ? (
        <Markdown text={a.answer} streaming={a.state === "running"} />
      ) : a.state === "running" ? (
        <Skeleton rows={2} />
      ) : null}
      {a.state === "failed" ? (
        <ErrorNote text={whyFailed(a, props.errors)} retry={props.retry} />
      ) : null}
      {a.state === "done" ? (
        <div className="btw-actions">
          <CopyButton getText={() => a.answer} />
          <Button
            size="sm"
            variant="ghost"
            onClick={() => props.onUse(a.answer)}
          >
            {t("chat.btw.use")}
          </Button>
        </div>
      ) : null}
    </li>
  );
}

/** The side questions (`/btw`) above the input box: asked and answered beside the chat, gone when closed. */
export function BtwPanel(props: {
  btw: Btw;
  errors: ErrorEnv;
  /** Take an answer into the conversation. */
  onUse: (text: string) => void;
}) {
  useT();
  const { btw } = props;
  const [more, setMore] = useState("");
  const list = useRef<HTMLUListElement>(null);
  const last = btw.items.at(-1);
  // the newest words stay in sight
  const grown = `${last?.id}:${last?.answer.length}:${last?.state}`;
  useEffect(() => {
    void grown;
    const el = list.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [grown]);
  if (!last) return null;

  const close = () => {
    setMore("");
    btw.close();
  };
  const ask = () => {
    const question = more.trim();
    if (question && btw.ask(question)) setMore("");
  };
  return (
    <section
      className="btw"
      aria-label={t("chat.btw.title")}
      onKeyDown={(e) => {
        if (e.key === "Escape" && !composing(e)) close();
      }}
    >
      <header className="btw-head">
        <MessageCircleQuestion size={16} aria-hidden="true" />
        <b>{t("chat.btw.title")}</b>
        <span className="btw-note">{t("chat.btw.note")}</span>
        <IconButton icon={X} label={t("chat.btw.close")} onClick={close} />
      </header>
      <ul className="btw-list" ref={list} aria-live="polite">
        {btw.items.map((a) => (
          <Row
            key={a.id}
            a={a}
            errors={props.errors}
            retry={() => btw.retry(a.id)}
            onUse={props.onUse}
          />
        ))}
      </ul>
      <div className="btw-more">
        <TextField
          value={more}
          placeholder={t("chat.btw.more")}
          aria-label={t("chat.btw.more")}
          onChange={(e) => setMore(e.target.value)}
          onKeyDown={(e) => {
            if (!isEnter(e)) return;
            e.preventDefault();
            ask();
          }}
        />
        <IconButton
          icon={SendHorizontal}
          label={t("chat.btw.ask")}
          disabled={more.trim() === ""}
          onClick={ask}
        />
      </div>
    </section>
  );
}
