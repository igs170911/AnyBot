import type { ReactNode } from "react";
import "./ui.css";

export type Status = "ok" | "wait" | "error" | "untested" | "running";

/** A small coloured pill with a dot: ok, wait, error, untested, running. */
export function StatusPill({
  status,
  children,
}: {
  status: Status;
  children: ReactNode;
}) {
  return (
    <span className={`st-pill st-pill-${status}`}>
      <i />
      {children}
    </span>
  );
}
