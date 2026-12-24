/** The boxes a person ticked in an answer's checklist, sent back as a message. */
import { type RefObject, useEffect, useState } from "react";
import { useT } from "../../i18n";
import { Button } from "../Button";
import { useWidgetActions } from "./widget/WidgetActions";

/** What was ticked here; a box the Bot had ticked already is not the person's choice. */
function ticked(root: HTMLElement | null): string[] {
  const boxes = root?.querySelectorAll<HTMLInputElement>(
    ".task-list-item > input",
  );
  return Array.from(boxes ?? [])
    .filter((b) => b.checked && !b.defaultChecked)
    .map((b) => b.getAttribute("aria-label") ?? "")
    .filter(Boolean);
}

/** 「送出勾選的（2）」, once something is ticked; only where a message can be sent. */
export function TickedSend({ root }: { root: RefObject<HTMLElement | null> }) {
  const t = useT();
  const actions = useWidgetActions();
  const [count, setCount] = useState(0);
  useEffect(() => {
    const box = root.current;
    const onChange = () => setCount(ticked(box).length);
    box?.addEventListener("change", onChange);
    return () => box?.removeEventListener("change", onChange);
  }, [root]);
  if (!actions || count === 0) return null;
  const send = () => {
    const lines = ticked(root.current).map((x) => `- ${x}`);
    setCount(0);
    if (lines.length)
      actions.send(`${t("ui.md.tickedHead")}\n${lines.join("\n")}`);
  };
  return (
    <Button size="sm" onClick={send}>
      {t("ui.md.tickedSend", { n: count })}
    </Button>
  );
}
