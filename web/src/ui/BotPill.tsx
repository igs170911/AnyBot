import type { ComponentProps, ReactNode } from "react";
import { RowButton } from "./RowButton";
import "./botPill.css";

/**
 * The chat header's capsule: just the Bot's small face and its name (使用者 12-04：緊湊、不要向下箭頭).
 * Pressing it opens the conversation list (docs/UI.md 第三節).
 */
export function BotPill({
  face,
  name,
  open = false,
  className,
  ...rest
}: Omit<ComponentProps<"button">, "children"> & {
  face: ReactNode;
  name: string;
  open?: boolean;
}) {
  return (
    <RowButton
      className={`bot-pill${className ? ` ${className}` : ""}`}
      aria-expanded={open}
      {...rest}
    >
      {face}
      <b className="bot-pill-name">{name}</b>
    </RowButton>
  );
}
