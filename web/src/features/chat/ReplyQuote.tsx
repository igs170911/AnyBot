import { X } from "lucide-react";
import { plainText } from "../../lib/plainText";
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
  return (
    <div className="reply-bar">
      <div className="reply-bar-body">
        <b>回覆 {props.who}</b>
        <span>{plainText(props.text)}</span>
      </div>
      <button
        type="button"
        className="ib"
        aria-label="取消回覆"
        title="取消回覆"
        onClick={props.onCancel}
      >
        <X size={15} />
      </button>
    </div>
  );
}
