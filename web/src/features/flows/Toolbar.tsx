import { Hand, type LucideIcon, MousePointer2 } from "lucide-react";
import type { ReactNode } from "react";
import { useT } from "../../i18n";
import { IconButton } from "../../ui/IconButton";
import type { Tool } from "./Board";

/** One tool button of the bottom toolbar; on while it is the tool in hand. */
export function ToolButton({
  tool,
  icon,
  current,
  pick,
}: {
  tool: Tool;
  icon: LucideIcon;
  current: Tool;
  pick: (t: Tool) => void;
}) {
  const t = useT();
  return (
    <IconButton
      icon={icon}
      label={t(`flows.tool.${tool}`)}
      aria-pressed={current === tool}
      onClick={() => pick(tool)}
    />
  );
}

/** The bottom toolbar: 選取、拖曳｜畫筆、便利貼、形狀、文字｜搜尋｜＋ 新增節點 (FR-wf-1). */
export function Toolbar({
  tool,
  pick,
  children,
}: {
  tool: Tool;
  pick: (t: Tool) => void;
  /** The groups after 選取、拖曳. */
  children?: ReactNode;
}) {
  const t = useT();
  return (
    <div
      className="fl-tools fl-float"
      role="toolbar"
      aria-label={t("flows.toolbar")}
    >
      <ToolButton
        tool="select"
        icon={MousePointer2}
        current={tool}
        pick={pick}
      />
      <ToolButton tool="hand" icon={Hand} current={tool} pick={pick} />
      {children}
    </div>
  );
}
