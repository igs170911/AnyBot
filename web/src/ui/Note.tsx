import type { ReactNode } from "react";
import "./parts.css";

/**
 * A line to heed, on the waiting colour: what a confirmation will cost, or
 * something that went wrong without stopping anything (a backup that went
 * to the default folder). Errors that stop something use `ErrorNote`.
 */
export function Note({ children }: { children: ReactNode }) {
  return (
    <div className="ui-note" role="note">
      {children}
    </div>
  );
}
