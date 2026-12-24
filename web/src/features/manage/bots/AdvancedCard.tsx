import { RotateCcw } from "lucide-react";
import { t, useT } from "../../../i18n";
import type { BotSettings } from "../../../lib/api";
import { ADVANCED, type Kind } from "../../../ui/botSettings";
import { FieldRow } from "../../../ui/FieldRow";
import { IconButton } from "../../../ui/IconButton";
import { Section } from "../../../ui/Section";
import { TextArea } from "../../../ui/TextArea";
import { TextField } from "../../../ui/TextField";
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
    return <Toggle label={label} on={value !== false} onChange={onChange} />;
  if (kind.type === "area")
    return (
      <TextArea
        aria-label={label}
        key={String(value)}
        rows={3}
        defaultValue={String(value ?? "")}
        onBlur={(e) => {
          if (e.target.value !== value) onChange(e.target.value);
        }}
      />
    );
  const numeric = kind.type === "int";
  return (
    <TextField
      aria-label={label}
      key={String(value)}
      type={numeric ? "number" : "text"}
      min={kind.type === "int" ? kind.min : undefined}
      max={kind.type === "int" ? kind.max : undefined}
      defaultValue={String(value)}
      placeholder={kind.type === "text" ? kind.placeholder : undefined}
      onBlur={(e) => {
        const text = e.target.value;
        const next = numeric ? Number(text) : text;
        if (next !== value && (!numeric || text !== "")) onChange(next);
      }}
    />
  );
}

/** The rarely changed settings: grey follows the default, bold with a dot is its own. */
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
  const ownSource = isDefault ? "default" : "bot";
  const own = ADVANCED.filter(
    (a) => settings[a.key]?.source === ownSource,
  ).length;
  const hint =
    own === 0
      ? undefined
      : `${t(isDefault ? "bots.changedDefault" : "bots.changedBot", { n: own })}${t("common.dot")}${t(isDefault ? "bots.legendDefault" : "bots.legendBot")}`;
  // the rules are for the check: without it they do nothing
  const checks = settings["bot.browser.post_check"]?.value !== false;
  const rows = ADVANCED.filter(
    (a) => checks || a.key !== "bot.browser.post_rules",
  );
  return (
    <Section title={t("bots.advanced")} hint={hint}>
      {rows.map(({ key, label, hint: say, kind }) => {
        const s = settings[key];
        const mine = s?.source === ownSource;
        return (
          <FieldRow
            key={key}
            label={label}
            hint={say}
            mode={mine ? "own" : "inherit"}
          >
            <Control
              label={label}
              kind={kind}
              value={s?.value}
              onChange={(v) => set(key, v)}
            />
            {mine && (
              <IconButton
                icon={RotateCcw}
                label={t("bots.restoreItem", { label })}
                onClick={() => reset(key)}
              />
            )}
          </FieldRow>
        );
      })}
    </Section>
  );
}
