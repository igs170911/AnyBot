import { ChevronDown, ChevronRight, RotateCcw } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../../i18n";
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
  useT();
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
        kind.type === "text"
          ? (kind.placeholder ?? t("bots.sameAsBot"))
          : undefined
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
  useT();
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
        {t("bots.advanced")}
        {own > 0 && (
          <span className="sub">
            {t("common.dot")}
            {isDefault
              ? t("bots.changedDefault", { n: own })
              : t("bots.changedBot", { n: own })}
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
                    aria-label={t("bots.restoreItem", { label })}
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
          {isDefault ? t("bots.legendDefault") : t("bots.legendBot")}
        </p>
      )}
    </section>
  );
}
