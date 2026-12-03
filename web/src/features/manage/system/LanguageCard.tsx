import { useCallback, useEffect, useState } from "react";
import { type Lang, setLang, useT } from "../../../i18n";
import { api } from "../../../lib/api";
import { useSettingSync } from "../../../lib/settingSync";
import { FieldRow } from "../../../ui/FieldRow";
import { Section } from "../../../ui/Section";
import { Segmented } from "../../../ui/Segmented";
import { saving } from "../../../ui/toastStore";

const KEY = "appearance.language";

function isLang(v: unknown): v is Lang {
  return v === "zh-TW" || v === "en";
}

/** 「介面語言」: a device setting, applied the moment it is chosen. */
export function LanguageCard() {
  const t = useT();
  const [value, setValue] = useState<Lang | null>(null);

  const load = useCallback(() => {
    api
      .getSetting(KEY)
      .then((r) => setValue(isLang(r.value) ? r.value : "zh-TW"))
      .catch(() => setValue("zh-TW"));
  }, []);
  useEffect(load, [load]);
  useSettingSync((c) => c.key === KEY, load);

  async function choose(next: Lang) {
    const before = value;
    setValue(next);
    setLang(next);
    const saved = await saving(() => api.putSetting(KEY, next));
    if (saved === undefined && before) {
      setValue(before);
      setLang(before);
    }
  }

  return (
    <div data-testid="language-card">
      <Section title={t("system.language.title")}>
        <FieldRow label={t("system.language.label")}>
          {value && (
            <Segmented
              label={t("system.language.label")}
              value={value}
              options={[
                { value: "zh-TW", label: t("system.language.zh") },
                { value: "en", label: t("system.language.en") },
              ]}
              onChange={choose}
            />
          )}
        </FieldRow>
      </Section>
    </div>
  );
}
