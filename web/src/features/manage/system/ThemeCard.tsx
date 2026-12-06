import { useCallback, useEffect, useState } from "react";
import { type Key, useT } from "../../../i18n";
import { api } from "../../../lib/api";
import { useSettingSync } from "../../../lib/settingSync";
import {
  ACCENTS,
  applyLook,
  LOOKS,
  type LookName,
  type LookValue,
  lookValue,
} from "../../../theme/looks";
import {
  applyTheme,
  isThemeChoice,
  type ThemeChoice,
} from "../../../theme/theme";
import { FieldRow } from "../../../ui/FieldRow";
import { Section } from "../../../ui/Section";
import { Segmented } from "../../../ui/Segmented";
import { Swatches } from "../../../ui/Swatches";
import { saving } from "../../../ui/toastStore";
import { LanguageRow } from "./LanguageRow";

const KEY = "appearance.theme";
const OPTIONS: { value: ThemeChoice; label: Key }[] = [
  { value: "light", label: "system.theme.light" },
  { value: "dark", label: "system.theme.dark" },
  { value: "system", label: "system.theme.system" },
];

type Looks = { [N in LookName]: LookValue<N> };
const NAMES = Object.keys(LOOKS) as LookName[];

/** One device setting shown at once and saved; put back when the save fails. */
async function save(
  key: string,
  value: string,
  put: () => void,
  undo: () => void,
) {
  put();
  const saved = await saving(() => api.putSetting(key, value));
  if (saved === undefined) undo();
}

/** 「外觀」: theme, accent, density, chat colour and language of this device (FR-set-9, 10, 13). */
export function ThemeCard() {
  const t = useT();
  const [value, setValue] = useState<ThemeChoice | null>(null);
  const [looks, setLooks] = useState<Looks | null>(null);
  const [error, setError] = useState("");

  const load = useCallback(() => {
    const theme = api.getSetting(KEY);
    const rest = Promise.all(NAMES.map((n) => api.getSetting(LOOKS[n].key)));
    Promise.all([theme, rest])
      .then(([th, vals]) => {
        setValue(isThemeChoice(th.value) ? th.value : "system");
        const next = Object.fromEntries(
          NAMES.map((n, i) => [n, lookValue(n, vals[i]?.value)]),
        ) as Looks;
        setLooks(next);
      })
      .catch(() => setError(t("system.theme.loadFailed")));
  }, [t]);
  useEffect(load, [load]);
  useSettingSync((c) => c.key.startsWith("appearance."), load);

  function choose(next: ThemeChoice) {
    const before = value;
    void save(
      KEY,
      next,
      () => {
        setValue(next);
        applyTheme(next);
      },
      () => {
        setValue(before);
        if (before) applyTheme(before);
      },
    );
  }

  function pick<N extends LookName>(name: N, next: LookValue<N>) {
    if (!looks) return;
    const before = looks[name];
    const key = LOOKS[name].key;
    void save(
      key,
      next,
      () => {
        setLooks((l) => (l ? { ...l, [name]: next } : l));
        applyLook(name, next);
      },
      () => {
        setLooks((l) => (l ? { ...l, [name]: before } : l));
        applyLook(name, before);
      },
    );
  }

  return (
    <Section title={t("system.theme.appearance")}>
      <FieldRow label={t("system.theme.theme")}>
        {value && (
          <Segmented
            label={t("system.theme.theme")}
            value={value}
            options={OPTIONS.map((o) => ({ ...o, label: t(o.label) }))}
            onChange={choose}
          />
        )}
      </FieldRow>
      {looks && (
        <>
          <FieldRow label={t("system.theme.accent")}>
            <Swatches
              label={t("system.theme.accent")}
              value={looks.accent}
              options={ACCENTS.map((a) => ({
                value: a,
                label: t(`system.theme.accents.${a}` as Key),
                color: `var(--accent-${a})`,
              }))}
              onChange={(v) => pick("accent", v)}
            />
          </FieldRow>
          <FieldRow label={t("system.theme.density")}>
            <Segmented
              label={t("system.theme.density")}
              value={looks.density}
              options={LOOKS.density.options.map((o) => ({
                value: o,
                label: t(`system.theme.${o}` as Key),
              }))}
              onChange={(v) => pick("density", v)}
            />
          </FieldRow>
          <FieldRow label={t("system.theme.chat")}>
            <Segmented
              label={t("system.theme.chat")}
              value={looks.chat}
              options={LOOKS.chat.options.map((o) => ({
                value: o,
                label: t(`system.theme.${o}` as Key),
              }))}
              onChange={(v) => pick("chat", v)}
            />
          </FieldRow>
        </>
      )}
      <LanguageRow />
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </Section>
  );
}
