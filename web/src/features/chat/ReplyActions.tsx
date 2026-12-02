import { Reply, Smile } from "lucide-react";
import { useRef } from "react";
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
  const smile = useRef<HTMLButtonElement>(null);
  return (
    <div className="hov">
      <button
        type="button"
        className="ib"
        ref={smile}
        title="新增表情回應"
        aria-label="新增表情回應"
        aria-expanded={props.picker}
        onClick={() => {
          props.setMenu(false);
          props.setPicker(!props.picker);
        }}
      >
        <Smile size={16} />
      </button>
      {props.onQuote ? (
        <button
          type="button"
          className="ib"
          title="回覆"
          aria-label="回覆"
          onClick={props.onQuote}
        >
          <Reply size={16} />
        </button>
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
      <time className="at" title="確切時間">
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
