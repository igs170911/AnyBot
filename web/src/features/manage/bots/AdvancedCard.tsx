import { ChevronDown, ChevronRight, RotateCcw } from "lucide-react";
import { useState } from "react";
import type { BotSettings } from "../../../lib/api";
import { ADVANCED, type Kind } from "../../../ui/botSettings";
import { Toggle } from "../../../ui/Toggle";

function Control({
  label,
  kind,
  value,
  onChange,
}: {
  label: string;
  kind: Kind;
  value: unknown;
  onChange: (v: unknown) => void;
}) {
  if (kind.type === "bool")
    return <Toggle label={label} on={value === true} onChange={onChange} />;
  if (kind.type === "choice")
    return (
      <select
        aria-label={label}
        value={String(value)}
        onChange={(e) => onChange(e.target.value)}
      >
        {kind.options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    );
  const numeric = kind.type === "int";
  return (
    <input
      aria-label={label}
      key={String(value)}
      type={numeric ? "number" : "text"}
      min={kind.type === "int" ? kind.min : undefined}
      max={kind.type === "int" ? kind.max : undefined}
      defaultValue={String(value)}
      placeholder={
        kind.type === "text" ? (kind.placeholder ?? "跟 Bot 一樣") : undefined
      }
      onBlur={(e) => {
        const text = e.target.value;
        const next = numeric ? Number(text) : text;
        if (next !== value && (!numeric || text !== "")) onChange(next);
      }}
    />
  );
}

/** Collapsed list of rarely changed settings: grey follows the default, bold with a dot is its own. */
export function AdvancedCard({
  settings,
  isDefault,
  set,
  reset,
}: {
  settings: BotSettings;
  isDefault: boolean;
  set: (key: string, v: unknown) => void;
  reset: (key: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const ownSource = isDefault ? "default" : "bot";
  const own = ADVANCED.filter(
    (a) => settings[a.key]?.source === ownSource,
  ).length;
  return (
    <section className="advanced">
      <button
        type="button"
        className="adv-head"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        {open ? <ChevronDown size={16} /> : <ChevronRight size={16} />}
        進階
        {own > 0 && (
          <span className="sub">
            ・{isDefault ? `有 ${own} 項改過` : `有 ${own} 項跟預設不同`}
          </span>
        )}
      </button>
      {open && (
        <div className="card list">
          {ADVANCED.map(({ key, label, kind }) => {
            const s = settings[key];
            const mine = s?.source === ownSource;
            return (
              <div key={key} className={`line${mine ? " own" : ""}`}>
                <span>{label}</span>
                <span className="val">
                  <Control
                    label={label}
                    kind={kind}
                    value={s?.value}
                    onChange={(v) => set(key, v)}
                  />
                  {mine && <i className="own-dot" />}
                </span>
                {mine && (
                  <button
                    type="button"
                    className="icon-btn"
                    aria-label={`還原 ${label}`}
                    onClick={() => reset(key)}
                  >
                    <RotateCcw size={15} />
                  </button>
                )}
              </div>
            );
          })}
        </div>
      )}
      {open && (
        <p className="legend sub">
          灰字＝跟著預設　粗字＝{isDefault ? "改過的" : "這個 Bot 自己設的"}
        </p>
      )}
    </section>
  );
}
