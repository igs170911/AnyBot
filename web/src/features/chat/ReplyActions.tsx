import { Reply, Smile } from "lucide-react";
import { useRef } from "react";
import { t, useT } from "../../i18n";
import { RowButton } from "../../ui/RowButton";
import { type MenuItem, MessageMenu } from "./MessageMenu";
import { ReactionPicker } from "./Reactions";
import { clock } from "./time";

/**
 * What shows beside an answer when the pointer is over it: add a reaction,
 * quote it, the ⋯ menu, and the exact time. The popovers are placed by
 * `usePlacement`, so they never run off the screen.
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
  onQuote?: () => void;
  onReact: (emoji: string) => void;
}) {
  useT();
  const smile = useRef<HTMLButtonElement>(null);
  return (
    <div className="hov">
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
      <MessageMenu
        items={props.items}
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
