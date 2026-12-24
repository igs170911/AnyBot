import { ListChecks, RefreshCw } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../i18n";
import type { Bot, BotItem } from "../../lib/api";
import type { MarginNote, MemoryUse } from "../../lib/chatTypes";
import { copyText } from "../../lib/clipboard";
import { useWidgetActions } from "../../ui/markdown/widget/WidgetActions";
import { metaLine } from "./chatState";
import { type MenuItem, useLongPress } from "./MessageMenu";
import {
  copyItem,
  forkItem,
  type MessageOps,
  plainItem,
  quoteItem,
  saveNoteItem,
  scheduleItems,
  selectItem,
} from "./messageOps";
import { Reply } from "./Reply";
import { ReplyActions } from "./ReplyActions";
import { stepsLabel } from "./stepState";
import { turnParts } from "./turnParts";

export function BotRow(props: {
  item: BotItem;
  who?: Bot;
  ops?: MessageOps;
  last: boolean;
  botName?: string;
  botId?: number;
  /** What the background tidying wrote after this answer. */
  margin?: MarginNote[];
  /** Notices said during this answer (e.g. an agent was stopped). */
  notices?: string[];
  /** Summaries of earlier talk made right after this answer. */
  summaries?: { text: string; seq: number }[];
  /** The memory the message before it used. */
  memory?: MemoryUse[];
}) {
  useT();
  const { item, ops, last } = props;
  const [picked, setPicked] = useState<number | null>(null);
  const [menu, setMenu] = useState(false);
  const [stepsOpen, setStepsOpen] = useState(false);
  // which picker is open: the one by the hover buttons, or the one by the pills
  const [picker, setPicker] = useState<"hov" | "pills" | null>(null);
  const chat = useWidgetActions();
  const press = useLongPress(() => setMenu(true));
  const all = [...item.versions, item];
  const at = Math.min(picked ?? all.length - 1, all.length - 1);
  const shown = all[at] ?? item;
  // copy, quote and the rest take the answer, not what was said on the way
  const answer = turnParts(shown).answer;
  const can = !!ops && last && ops.idle && item.status !== "running";
  const settled = !!ops && item.status !== "running";
  const menuItems: MenuItem[] = [];
  if (ops && settled) {
    if (answer)
      menuItems.push(
        copyItem(answer),
        selectItem(ops, answer),
        quoteItem(ops, answer, props.who?.name),
        plainItem(answer),
        saveNoteItem(answer, props.who?.id, ops.threadId, shown.seq),
        ...scheduleItems(ops, answer),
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
        botId={props.botId}
        margin={props.margin}
        notices={props.notices}
        summaries={props.summaries}
        memory={props.memory}
        again={can ? ops.onRegenerate : undefined}
        onNext={can ? chat?.send : undefined}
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
          onCopy={answer ? () => void copyText(answer) : undefined}
          onQuote={
            answer ? () => ops.onQuote(answer, props.who?.name) : undefined
          }
          onReact={(e) => react(e, !shown.reactions.includes(e))}
        />
      ) : null}
    </div>
  );
}
