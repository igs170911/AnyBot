import { useCallback, useEffect, useState } from "react";
import { type Key, useT } from "../../../i18n";
import { api } from "../../../lib/api";
import { useSettingSync } from "../../../lib/settingSync";
import {
  applyTheme,
  isThemeChoice,
  type ThemeChoice,
} from "../../../theme/theme";
import { FieldRow } from "../../../ui/FieldRow";
import { Section } from "../../../ui/Section";
import { Segmented } from "../../../ui/Segmented";
import { saving } from "../../../ui/toastStore";

const KEY = "appearance.theme";
const OPTIONS: { value: ThemeChoice; label: Key }[] = [
  { value: "light", label: "system.theme.light" },
  { value: "dark", label: "system.theme.dark" },
  { value: "system", label: "system.theme.system" },
];

export function ThemeCard() {
  const t = useT();
  const [value, setValue] = useState<ThemeChoice | null>(null);
  const [error, setError] = useState("");

  const load = useCallback(() => {
    api
      .getSetting(KEY)
      .then((r) => setValue(isThemeChoice(r.value) ? r.value : "system"))
      .catch(() => setError(t("system.theme.loadFailed")));
  }, [t]);
  useEffect(load, [load]);
  useSettingSync((c) => c.key === KEY, load);

  async function choose(next: ThemeChoice) {
    const before = value;
    setValue(next);
    applyTheme(next);
    const saved = await saving(() => api.putSetting(KEY, next));
    if (saved === undefined) {
      setValue(before);
      if (before) applyTheme(before);
    }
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
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </Section>
  );
}
