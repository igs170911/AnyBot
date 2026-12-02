import { Reply, Smile } from "lucide-react";
import { useLayoutEffect, useRef } from "react";
import { type MenuItem, MessageMenu } from "./MessageMenu";
import { ReactionPicker } from "./Reactions";
import { clock } from "./time";

/** Open a popover upwards when hanging it below would be cut off by the scroller. */
export function useFlipUp(
  open: boolean,
  el: React.RefObject<HTMLElement | null>,
) {
  useLayoutEffect(() => {
    const pop = el.current?.querySelector<HTMLElement>(".react-pop, .msg-pop");
    const box = el.current?.closest<HTMLElement>(".chat-scroll");
    if (!open || !pop || !box) return;
    pop.classList.remove("up");
    const p = pop.getBoundingClientRect();
    const b = box.getBoundingClientRect();
    const a = el.current?.getBoundingClientRect();
    if (a && p.bottom > b.bottom && a.top - b.top > p.height)
      pop.classList.add("up");
  });
}

/**
 * What shows beside an answer when the pointer is over it: add a reaction,
 * quote it, the ⋯ menu, and the exact time. All popovers hang from the right
 * edge of the chat column, so they never run off the screen.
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
  const box = useRef<HTMLDivElement>(null);
  useFlipUp(props.menu || props.picker, box);
  return (
    <div className="hov" ref={box}>
      <button
        type="button"
        className="ib"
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
