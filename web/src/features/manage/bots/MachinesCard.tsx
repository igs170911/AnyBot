import { t, useT } from "../../../i18n";
import type { BotSettings } from "../../../lib/api";
import { useMachines } from "../../../lib/useMachines";
import { FieldRow } from "../../../ui/FieldRow";
import { Section } from "../../../ui/Section";
import { Select } from "../../../ui/Select";
import { Toggle } from "../../../ui/Toggle";

/** The machine refs a Bot may use, from its setting (a JSON list in text). */
export function allowedOf(settings: BotSettings): string[] {
  const raw = settings["bot.machines"]?.value;
  try {
    const list: unknown = typeof raw === "string" ? JSON.parse(raw) : [];
    return Array.isArray(list) ? list.map(String) : [];
  } catch {
    return [];
  }
}

/**
 * The machines a Bot may use and where a new conversation starts (FR-mach-11).
 * Nothing shows until there is a machine besides the host.
 */
export function MachinesCard({
  settings,
  set,
}: {
  settings: BotSettings;
  set: (key: string, v: unknown, what?: string) => void;
}) {
  useT();
  const all = useMachines();
  const hands = all.filter((m) => !m.is_host);
  const host = all.find((m) => m.is_host);
  if (hands.length === 0) return null;
  const allowed = allowedOf(settings);
  const fallback = String(settings["bot.machine_default"]?.value ?? "host");
  const toggle = (ref: string, on: boolean) => {
    const next = on ? [...allowed, ref] : allowed.filter((r) => r !== ref);
    set(
      "bot.machines",
      JSON.stringify([...new Set(next)]),
      t("machines.bot.title"),
    );
  };
  return (
    <Section title={t("machines.bot.title")}>
      <FieldRow label={t("machines.bot.default")}>
        <Select
          label={t("machines.bot.default")}
          value={fallback}
          options={[
            { value: "host", label: host?.name ?? t("gate.machine.host") },
            ...hands.map((m) => ({ value: m.ref, label: m.name })),
          ]}
          onChange={(v) =>
            set("bot.machine_default", v, t("machines.bot.default"))
          }
        />
      </FieldRow>
      {hands.map((m) => (
        <FieldRow key={m.id} label={m.name}>
          <Toggle
            label={t("machines.bot.may", { name: m.name })}
            on={allowed.includes(m.ref)}
            onChange={(on) => toggle(m.ref, on)}
          />
        </FieldRow>
      ))}
    </Section>
  );
}
