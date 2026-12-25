import { RefreshCw } from "lucide-react";
import { t, useT } from "../../i18n";
import type { AttachmentInfo, MemoryUse } from "../../lib/api";
import type { AskedBy } from "../../lib/chatTypes";
import { Linkify } from "../../ui/markdown/Linkify";
import { RowButton } from "../../ui/RowButton";
import { BotLink } from "./BotLink";
import { LongText } from "./LongText";
import { MemoryUsed } from "./MemoryUsed";
import { Files, Row } from "./MessageParts";
import {
  copyItem,
  forkItem,
  type MessageOps,
  quoteItem,
  rewindItems,
  scheduleItems,
  selectItem,
} from "./messageOps";
import { BotReactions } from "./Reactions";
import { BubbleText } from "./ReplyQuote";

export function UserRow(props: {
  text: string;
  files?: AttachmentInfo[];
  memory?: MemoryUse[];
  /** The Bot that put this question here (ask_bot): 「@甲 問你：」 comes first. */
  askedBy?: AskedBy | null;
  /** Emoji the Bot put on it. */
  botReactions?: string[];
  seq: number;
  ops?: MessageOps;
  noReply: boolean;
  /** Said while a turn worked: there is no moment before it to go back to. */
  interjected?: boolean;
}) {
  useT();
  const { ops, text, seq } = props;
  const items = ops
    ? [
        copyItem(text),
        selectItem(ops, text),
        quoteItem(ops, text, t("chat.msg.you")),
        ...scheduleItems(ops, text),
        forkItem(ops, seq),
        ...rewindItems(ops, text, seq, props.interjected ?? false),
      ]
    : null;
  return (
    <>
      <Row className="msg-row user" seq={seq} items={items} menuFirst>
        <div className="bubble">
          {props.askedBy ? (
            <p className="asked-by">
              <BotLink
                id={props.askedBy.bot_id}
                name={props.askedBy.name}
                thread={props.askedBy.thread_id}
                seq={props.askedBy.seq ?? undefined}
              />{" "}
              {t("chat.steps.askedYou")}
            </p>
          ) : null}
          {text ? (
            <LongText text={text}>
              <BubbleText text={text} render={(t) => <Linkify text={t} />} />
            </LongText>
          ) : null}
          <Files files={props.files} />
        </div>
      </Row>
      <BotReactions emojis={props.botReactions ?? []} />
      {props.memory && props.memory.length > 0 ? (
        <MemoryUsed items={props.memory} />
      ) : null}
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
