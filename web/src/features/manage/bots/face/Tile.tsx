import { Check, Lock, LockOpen } from "lucide-react";
import type { ReactNode } from "react";
import { t, useT } from "../../../../i18n";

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
  useT();
  return (
    <div className="fe-sect">
      <span>{title}</span>
      <i />
      {toggleLock && (
        <button
          type="button"
          className={`fe-lock${locked ? " on" : ""}`}
          aria-label={t(locked ? "face.lock.unlock" : "face.lock.lock", {
            title,
          })}
          aria-pressed={locked}
          title={t(locked ? "face.lock.lockedTip" : "face.lock.unlockedTip")}
          onClick={toggleLock}
        >
          {locked ? <Lock size={14} /> : <LockOpen size={14} />}
        </button>
      )}
    </div>
  );
}
