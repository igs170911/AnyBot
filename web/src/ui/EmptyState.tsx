import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import "./parts.css";

/** Nothing here yet: a 20px icon, one line, and at most one secondary button. */
export function EmptyState({
  icon: Icon,
  text,
  action,
}: {
  icon: LucideIcon;
  text: string;
  action?: ReactNode;
}) {
  return (
    <div className="ui-empty">
      <Icon size={20} aria-hidden="true" />
      <p>{text}</p>
      {action}
    </div>
  );
}
