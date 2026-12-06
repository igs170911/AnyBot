import { ListChecks, RefreshCw } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../i18n";
import type { Bot, BotItem } from "../../lib/api";
import { metaLine } from "./chatState";
import { type MenuItem, useLongPress } from "./MessageMenu";
import {
  copyItem,
  forkItem,
  type MessageOps,
  plainItem,
  quoteItem,
  scheduleItems,
  selectItem,
} from "./messageOps";
import { Reply } from "./Reply";
import { ReplyActions } from "./ReplyActions";
import { stepsLabel } from "./stepState";

export function BotRow(props: {
  item: BotItem;
  who?: Bot;
  ops?: MessageOps;
  last: boolean;
  botName?: string;
}) {
  useT();
  const { item, ops, last } = props;
  const [picked, setPicked] = useState<number | null>(null);
  const [menu, setMenu] = useState(false);
  const [stepsOpen, setStepsOpen] = useState(false);
  // which picker is open: the one by the hover buttons, or the one by the pills
  const [picker, setPicker] = useState<"hov" | "pills" | null>(null);
  const press = useLongPress(() => setMenu(true));
  const all = [...item.versions, item];
  const at = Math.min(picked ?? all.length - 1, all.length - 1);
  const shown = all[at] ?? item;
  const can = !!ops && last && ops.idle && item.status !== "running";
  const settled = !!ops && item.status !== "running";
  const menuItems: MenuItem[] = [];
  if (ops && settled) {
    if (shown.text)
      menuItems.push(
        copyItem(shown.text),
        selectItem(ops, shown.text),
        quoteItem(ops, shown.text, props.who?.name),
        plainItem(shown.text),
        ...scheduleItems(ops, shown.text),
      );
    if (can)
      menuItems.push({
        key: "again",
        label: t("chat.msg.regenerate"),
        icon: RefreshCw,
        group: "turn",
        run: ops.onRegenerate,
      });
    const n = shown.steps?.length ?? 0;
    if (n > 0)
      menuItems.push({
        key: "steps",
        label: stepsLabel(n, stepsOpen),
        icon: ListChecks,
        group: "turn",
        run: () => setStepsOpen(!stepsOpen),
      });
    menuItems.push(forkItem(ops, item.end_seq));
  }
  const react = (emoji: string, on: boolean) =>
    ops?.onReact(shown.seq, emoji, on);
  const info = [ops?.service(shown.provider_id ?? null), metaLine(shown)]
    .filter(Boolean)
    .join(" · ");
  return (
    <div
      className={menu || picker ? "msg-row busy" : "msg-row"}
      data-seq={item.seq}
      {...press}
    >
      <Reply
        item={item}
        shown={shown}
        all={all.length}
        at={at}
        who={props.who}
        botName={props.botName}
        again={can ? ops.onRegenerate : undefined}
        fallback={can ? ops.onFallback : undefined}
        errors={ops?.errors}
        steps={stepsOpen}
        threadId={ops?.threadId}
        onSteps={() => setStepsOpen(!stepsOpen)}
        latest={last}
        ops={ops && last ? ops : undefined}
        pick={setPicked}
        reacts={
          ops && settled
            ? {
                onRemove: (e) => react(e, false),
                picking: picker === "pills",
                setPicking: (o) => {
                  setMenu(false);
                  setPicker(o ? "pills" : null);
                },
                onPick: (e) => react(e, !shown.reactions.includes(e)),
              }
            : undefined
        }
      />
      {ops && settled && menuItems.length > 0 ? (
        <ReplyActions
          items={menuItems}
          info={info}
          at={shown.at_ms}
          mine={shown.reactions}
          menu={menu}
          setMenu={setMenu}
          picker={picker === "hov"}
          setPicker={(o) => setPicker(o ? "hov" : null)}
          onQuote={
            shown.text
              ? () => ops.onQuote(shown.text, props.who?.name)
              : undefined
          }
          onReact={(e) => react(e, !shown.reactions.includes(e))}
        />
      ) : null}
    </div>
  );
}
