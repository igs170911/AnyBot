import { useCallback, useEffect, useState } from "react";
import { useT } from "../../../i18n";
import { api, type TimeZones } from "../../../lib/api";
import { useSettingSync } from "../../../lib/settingSync";
import { FieldRow } from "../../../ui/FieldRow";
import { Select } from "../../../ui/Select";
import { saving } from "../../../ui/toastStore";

const KEY = "system.timezone";

/**
 * 「時區」 in the 這台電腦 card (FR-set-14): the host's own (empty value) or
 * one from the server's list, picked in a Select that narrows as you type.
 * The Bot's today, the journal, schedules and backups follow it.
 */
export function TimezoneRow() {
  const t = useT();
  const [zones, setZones] = useState<TimeZones | null>(null);
  const [value, setValue] = useState<string | null>(null);

  const load = useCallback(() => {
    Promise.all([api.timezones(), api.getSetting(KEY)])
      .then(([z, s]) => {
        setZones(z);
        setValue(typeof s.value === "string" ? s.value : "");
      })
      .catch(() => setValue(null));
  }, []);
  useEffect(load, [load]);
  useSettingSync((c) => c.key === KEY, load);

  async function choose(next: string) {
    const before = value;
    setValue(next);
    const saved = await saving(() => api.putSetting(KEY, next));
    if (saved === undefined) setValue(before);
  }

  return (
    <FieldRow label={t("system.timezone.label")}>
      {zones && value !== null && (
        <Select
          label={t("system.timezone.label")}
          value={value}
          search
          options={[
            {
              value: "",
              label: t("system.timezone.host", { zone: zones.host }),
            },
            ...zones.names.map((n) => ({ value: n, label: n })),
          ]}
          onChange={(v) => void choose(v)}
        />
      )}
    </FieldRow>
  );
}
