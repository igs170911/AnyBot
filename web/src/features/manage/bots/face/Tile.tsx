import { Check, Lock, LockOpen } from "lucide-react";
import type { ReactNode } from "react";

/** A big rounded choice: selected shows the accent ring and a check. */
export function Tile({
  on,
  label,
  name,
  pick,
  children,
  none,
}: {
  on: boolean;
  /** Accessible name. */
  label: string;
  /** The words under the picture. */
  name: string;
  pick: () => void;
  children: ReactNode;
  /** The 「不戴」 style: dashed, icon only. */
  none?: boolean;
}) {
  return (
    <button
      type="button"
      className={`fe-tile${on ? " on" : ""}${none ? " none" : ""}`}
      aria-label={label}
      aria-pressed={on}
      onClick={pick}
    >
      {children}
      {on && !none && (
        <span className="fe-check" aria-hidden>
          <Check size={12} />
        </span>
      )}
      <span className="fe-tile-name">{name}</span>
    </button>
  );
}

/** A section title with a rule and the lock that keeps it fixed on 再捏一次. */
export function Section({
  title,
  locked,
  toggleLock,
}: {
  title: string;
  locked?: boolean;
  toggleLock?: () => void;
}) {
  return (
    <div className="fe-sect">
      <span>{title}</span>
      <i />
      {toggleLock && (
        <button
          type="button"
          className={`fe-lock${locked ? " on" : ""}`}
          aria-label={`${locked ? "解開" : "鎖住"}${title}（再捏一次時${locked ? "會換" : "不會換"}）`}
          aria-pressed={locked}
          title={locked ? "鎖住了：再捏一次不會換" : "再捏一次時保持不變"}
          onClick={toggleLock}
        >
          {locked ? <Lock size={14} /> : <LockOpen size={14} />}
        </button>
      )}
    </div>
  );
}
