import { RefreshCw } from "lucide-react";
import { t, useT } from "../../i18n";
import type { AttachmentInfo } from "../../lib/api";
import { Linkify } from "../../ui/markdown/Linkify";
import { RowButton } from "../../ui/RowButton";
import { Files, Row } from "./MessageParts";
import {
  copyItem,
  forkItem,
  type MessageOps,
  quoteItem,
  selectItem,
} from "./messageOps";
import { BubbleText } from "./ReplyQuote";

export function UserRow(props: {
  text: string;
  files?: AttachmentInfo[];
  seq: number;
  ops?: MessageOps;
  noReply: boolean;
}) {
  useT();
  const { ops, text, seq } = props;
  const items = ops
    ? [
        copyItem(text),
        selectItem(ops, text),
        quoteItem(ops, text, t("chat.msg.you")),
        forkItem(ops, seq),
      ]
    : null;
  return (
    <>
      <Row className="msg-row user" seq={seq} items={items} menuFirst>
        <div className="bubble">
          {text ? (
            <BubbleText text={text} render={(t) => <Linkify text={t} />} />
          ) : null}
          <Files files={props.files} />
        </div>
      </Row>
      {ops && props.noReply ? (
        <p className="noreply">
          {t("chat.msg.noReply")}
          <RowButton onClick={ops.onResend}>
            <RefreshCw size={13} />
            {t("chat.msg.resend")}
          </RowButton>
        </p>
      ) : null}
    </>
  );
}
