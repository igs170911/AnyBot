import type { ReactNode } from "react";
import "./ui.css";

/** A kind or category (「指令密鑰」); a status goes in StatusPill instead. */
export function Tag({ children }: { children: ReactNode }) {
  return <span className="tag">{children}</span>;
}
