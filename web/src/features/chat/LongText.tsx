import { type ReactNode, useState } from "react";
import { useT } from "../../i18n";
import { RowButton } from "../../ui/RowButton";

/** Past either of these a sent message is a pasted text: it folds, so the answer stays near. */
const LINES = 12;
const CHARS = 600;

/** Whether a sent message is long enough to fold. */
export const isLong = (text: string): boolean =>
  text.length > CHARS || text.split("\n").length > LINES;

/** The words of a sent message; a long one shows its beginning, and all of it on a press. */
export function LongText({
  text,
  children,
}: {
  text: string;
  children: ReactNode;
}) {
  const t = useT();
  const [all, setAll] = useState(false);
  if (!isLong(text)) return children;
  return (
    <>
      <div className={all ? undefined : "bubble-fold"}>{children}</div>
      <RowButton
        className="bubble-more"
        aria-expanded={all}
        onClick={() => setAll(!all)}
      >
        {t(all ? "chat.msg.less" : "chat.msg.whole")}
      </RowButton>
    </>
  );
}
