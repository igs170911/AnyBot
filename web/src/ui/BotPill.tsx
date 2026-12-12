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
  subtitle,
  open = false,
  className,
  ...rest
}: Omit<ComponentProps<"button">, "children"> & {
  face: ReactNode;
  name: string;
  subtitle?: string;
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
      {subtitle ? (
        <span className="bot-pill-sub" aria-hidden="true">
          · {subtitle}
        </span>
      ) : null}
    </RowButton>
  );
}
