import { X } from "lucide-react";
import { t, useT } from "../../i18n";
import { plainText } from "../../lib/plainText";
import { RowButton } from "../../ui/RowButton";
import { splitQuote } from "./quote";

/** The words of a sent message: a reply shows what it answers as a small block on top. */
export function BubbleText(props: {
  text: string;
  render?: (rest: string) => React.ReactNode;
}) {
  const { quote, rest } = splitQuote(props.text);
  return (
    <>
      {quote ? <p className="bubble-quote">{plainText(quote)}</p> : null}
      {rest ? (props.render ? props.render(rest) : rest) : null}
    </>
  );
}

/** Above the input while replying: whom and what, and ✕ to drop it. */
export function ReplyBar(props: {
  who: string;
  text: string;
  onCancel: () => void;
}) {
  useT();
  return (
    <div className="reply-bar">
      <div className="reply-bar-body">
        <b>{t("chat.reply.to", { who: props.who })}</b>
        <span>{plainText(props.text)}</span>
      </div>
      <RowButton
        className="ib"
        aria-label={t("chat.reply.cancel")}
        title={t("chat.reply.cancel")}
        onClick={props.onCancel}
      >
        <X size={15} />
      </RowButton>
    </div>
  );
}
