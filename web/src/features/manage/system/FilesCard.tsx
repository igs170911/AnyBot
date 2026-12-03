import { useCallback, useEffect, useState } from "react";
import { useT } from "../../../i18n";
import { activityApi, type FilesUsage } from "../../../lib/activityApi";
import { humanBytes } from "../../../lib/activityState";
import { api } from "../../../lib/api";
import { useSettingSync } from "../../../lib/settingSync";
import { FieldRow } from "../../../ui/FieldRow";
import { ListRow } from "../../../ui/ListRow";
import { Section } from "../../../ui/Section";
import { TextField } from "../../../ui/TextField";
import { saving } from "../../../ui/toastStore";

const KEY = "files.max_mb";

/** 「檔案空間」: how much space files/ takes, the biggest files, and the size limit. */
export function FilesCard() {
  const t = useT();
  const [usage, setUsage] = useState<FilesUsage | null>(null);
  const [failed, setFailed] = useState(false);
  const [max, setMax] = useState("");
  const loadMax = useCallback(() => {
    api
      .getSetting(KEY)
      .then((r) => setMax(String(r.value)))
      .catch(() => undefined);
  }, []);
  useEffect(() => {
    activityApi
      .filesUsage()
      .then(setUsage)
      .catch(() => setFailed(true));
    loadMax();
  }, [loadMax]);
  useSettingSync((c) => c.key === KEY, loadMax);
  return (
    <div data-testid="files-card">
      <Section title={t("system.files.title")} hint={t("system.files.maxHelp")}>
        {failed ? (
          <p className="msg bad">{t("system.files.loadFailed")}</p>
        ) : null}
        {usage ? (
          <p data-testid="files-used">
            {t("system.files.used", {
              size: humanBytes(usage.bytes),
              n: usage.files,
            })}
          </p>
        ) : null}
        {usage && usage.biggest.length > 0 ? (
          <>
            <p className="sub">{t("system.files.biggest")}</p>
            <ul className="files-biggest">
              {usage.biggest.map((f) => (
                <li key={`${f.name}-${f.bytes}`}>
                  <ListRow title={f.name} time={humanBytes(f.bytes)} />
                </li>
              ))}
            </ul>
          </>
        ) : null}
        <FieldRow label={t("system.files.max")}>
          <TextField
            id="files-max"
            aria-label={t("system.files.max")}
            className="files-max"
            inputMode="numeric"
            value={max}
            onChange={(e) => setMax(e.target.value)}
            onBlur={() => {
              const n = Number(max);
              if (Number.isInteger(n) && n >= 1)
                void saving(
                  () => api.putSetting(KEY, n),
                  t("system.files.saved"),
                );
            }}
          />
        </FieldRow>
      </Section>
    </div>
  );
}
