import { useCallback, useEffect, useState } from "react";
import { useT } from "../../../i18n";
import { api } from "../../../lib/api";
import { useSettingSync } from "../../../lib/settingSync";
import { FieldRow } from "../../../ui/FieldRow";
import { TextField } from "../../../ui/TextField";
import { Toggle } from "../../../ui/Toggle";
import { saving } from "../../../ui/toastStore";

const NUMBERS = [
  ["browser.open_wait_s", "security.browser.openWait", 1, 120],
  ["browser.max_tabs", "security.browser.maxTabs", 1, 20],
  ["browser.confirm_s", "security.browser.confirmS", 1, 60],
  ["browser.post_keep_days", "security.browser.keepDays", 1, 3650],
] as const;
const CLOSE = "browser.close_when_done";
const KEYS: string[] = [CLOSE, ...NUMBERS.map((n) => n[0])];

type Values = Record<string, unknown>;

/** The browser's settings (FR-br-24), as rows; a number is saved when its box is left. */
export function BrowserSettings() {
  const t = useT();
  const [values, setValues] = useState<Values>({});
  const load = useCallback(() => {
    for (const key of KEYS)
      api
        .getSetting(key)
        .then((r) => setValues((v) => ({ ...v, [key]: r.value })))
        .catch(() => undefined);
  }, []);
  useEffect(load, [load]);
  useSettingSync((c) => KEYS.includes(c.key), load);
  const save = (key: string, label: string, value: unknown) =>
    saving(
      () => api.putSetting(key, value),
      t("security.browser.saved", { label }),
    ).then((r) => r && setValues((v) => ({ ...v, [key]: r.value })));
  return (
    <>
      {NUMBERS.map(([key, label, min, max]) => (
        <FieldRow key={key} label={t(label)}>
          <TextField
            aria-label={t(label)}
            inputMode="numeric"
            key={String(values[key])}
            defaultValue={String(values[key] ?? "")}
            onBlur={(e) => {
              const n = Number(e.target.value);
              if (
                e.target.value !== "" &&
                Number.isInteger(n) &&
                n >= min &&
                n <= max &&
                n !== values[key]
              )
                void save(key, t(label), n);
            }}
          />
        </FieldRow>
      ))}
      <FieldRow label={t("security.browser.closeWhenDone")}>
        <Toggle
          label={t("security.browser.closeWhenDone")}
          on={values[CLOSE] !== false}
          onChange={(v) =>
            void save(CLOSE, t("security.browser.closeWhenDone"), v)
          }
        />
      </FieldRow>
    </>
  );
}
