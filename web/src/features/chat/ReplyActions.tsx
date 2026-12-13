import { Check, Copy, Reply, Smile } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { t, useT } from "../../i18n";
import { RowButton } from "../../ui/RowButton";
import { type MenuItem, MessageMenu } from "./MessageMenu";
import { ReactionPicker } from "./Reactions";
import { clock } from "./time";

const COPIED_MS = 1500;

/**
 * What shows below an answer: copy, save, add a
 * reaction, quote it, the ⋯ menu, and the exact time. The popovers are placed
 * by `usePlacement`, so they never run off the screen.
 */
export function ReplyActions(props: {
  items: MenuItem[];
  info: string;
  at: number;
  mine: string[];
  menu: boolean;
  setMenu: (open: boolean) => void;
  picker: boolean;
  setPicker: (open: boolean) => void;
  onCopy?: () => void;
  onQuote?: () => void;
  onReact: (emoji: string) => void;
}) {
  useT();
  const save = props.items.find((item) => item.key === "saveNote");
  const smile = useRef<HTMLButtonElement>(null);
  const [copied, setCopied] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const copy = () => {
    if (!props.onCopy) return;
    props.onCopy();
    setCopied(true);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setCopied(false), COPIED_MS);
  };
  return (
    <div className="hov">
      {props.onCopy ? (
        <RowButton
          className="ib"
          title={copied ? t("ui.md.copied") : t("chat.menu.copy")}
          aria-label={copied ? t("ui.md.copied") : t("chat.menu.copy")}
          onClick={copy}
        >
          {copied ? <Check size={16} /> : <Copy size={16} />}
        </RowButton>
      ) : null}
      <RowButton
        className="ib"
        ref={smile}
        title={t("chat.react.add")}
        aria-label={t("chat.react.add")}
        aria-expanded={props.picker}
        onClick={() => {
          props.setMenu(false);
          props.setPicker(!props.picker);
        }}
      >
        <Smile size={16} />
      </RowButton>
      {props.onQuote ? (
        <RowButton
          className="ib"
          title={t("chat.reply.reply")}
          aria-label={t("chat.reply.reply")}
          onClick={props.onQuote}
        >
          <Reply size={16} />
        </RowButton>
      ) : null}
      {save ? (
        <RowButton
          className="ib"
          title={save.label}
          aria-label={save.label}
          onClick={save.run}
        >
          <save.icon size={16} />
        </RowButton>
      ) : null}
      <MessageMenu
        items={props.items.filter((item) => item !== save)}
        info={props.info}
        open={props.menu}
        setOpen={(o) => {
          if (o) props.setPicker(false);
          props.setMenu(o);
        }}
      />
      <time className="at" title={t("chat.reply.exactTime")}>
        {clock(props.at)}
      </time>
      {props.picker ? (
        <ReactionPicker
          anchor={smile}
          align="end"
          mine={props.mine}
          onPick={(e) => {
            props.setPicker(false);
            props.onReact(e);
          }}
        />
      ) : null}
    </div>
  );
}
