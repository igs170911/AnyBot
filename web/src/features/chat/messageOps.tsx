import {
  ClipboardType,
  Copy,
  GitBranch,
  Quote,
  TextSelect,
} from "lucide-react";
import { t } from "../../i18n";
import { copyText } from "../../lib/clipboard";
import type { Decision } from "../../lib/loopApi";
import { plainLines } from "../../lib/plainText";
import type { ErrorEnv } from "./ErrorCard";
import type { MenuItem } from "./MessageMenu";
import { splitQuote } from "./quote";

/** What can be done with a message; the chat gives these to its own messages only. */
export type MessageOps = {
  /** Name of the service with this id, for the ⋯ menu's last line. */
  service: (id: number | null) => string;
  /** Put the words of a message in the panel under the chat, to select a part. */
  onSelect: (text: string) => void;
  onReact: (seq: number, emoji: string, on: boolean) => void;
  /** Nothing is running or waiting, so an answer may be written again. */
  idle: boolean;
  onFork: (seq: number) => void;
  /** Reply to a message; `who` is whose it was (the chat's Bot when absent). */
  onQuote: (text: string, who?: string) => void;
  onRegenerate: () => void;
  onResend: () => void;
  /** Write the last answer again starting with the Bot's fallback model. */
  onFallback: () => void;
  /** What the error card of a failed answer needs. */
  errors: ErrorEnv;
  /** Answer the step-limit card or the stuck card. */
  onDecide: (d: Decision) => void;
  /** 「繼續」 on the card of an interrupted turn. */
  onResume: () => void;
  /** The thread being shown, to read a step's prompt from. */
  threadId: number | null;
};

export function copyItem(text: string): MenuItem {
  return {
    key: "copy",
    label: t("chat.menu.copy"),
    icon: <Copy size={14} />,
    run: () => void copyText(text),
  };
}

export function quoteItem(
  ops: MessageOps,
  text: string,
  who?: string,
): MenuItem {
  return {
    key: "quote",
    label: t("chat.menu.quote"),
    icon: <Quote size={14} />,
    run: () => ops.onQuote(splitQuote(text).rest || text, who),
  };
}

export function plainItem(text: string): MenuItem {
  return {
    key: "plain",
    label: t("chat.menu.plain"),
    icon: <ClipboardType size={14} />,
    run: () => void copyText(plainLines(text)),
  };
}

export function selectItem(ops: MessageOps, text: string): MenuItem {
  return {
    key: "select",
    label: t("chat.menu.select"),
    icon: <TextSelect size={14} />,
    run: () => ops.onSelect(plainLines(text)),
  };
}

export function forkItem(ops: MessageOps, seq: number): MenuItem {
  return {
    key: "fork",
    label: t("chat.menu.fork"),
    icon: <GitBranch size={14} />,
    run: () => ops.onFork(seq),
  };
}
