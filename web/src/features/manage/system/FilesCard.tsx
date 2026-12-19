import { useCallback, useEffect, useState } from "react";
import { useT } from "../../../i18n";
import { activityApi, type FilesUsage } from "../../../lib/activityApi";
import { humanBytes } from "../../../lib/activityState";
import { api } from "../../../lib/api";
import { useSettingSync } from "../../../lib/settingSync";
import { ErrorNote } from "../../../ui/ErrorNote";
import { FieldRow } from "../../../ui/FieldRow";
import { ListRow } from "../../../ui/ListRow";
import { Section } from "../../../ui/Section";
import { Skeleton } from "../../../ui/Skeleton";
import { TextField } from "../../../ui/TextField";
import { saving } from "../../../ui/toastStore";

const KEY = "files.max_mb";
const TEMP_KEEP_KEY = "files.temp_keep_hours";

/** 「檔案空間」: how much space files/ takes, the biggest files, and the size limit. */
export function FilesCard() {
  const t = useT();
  const [usage, setUsage] = useState<FilesUsage | null>(null);
  const [failed, setFailed] = useState(false);
  const [max, setMax] = useState("");
  const [tempKeep, setTempKeep] = useState("");
  const loadMax = useCallback(() => {
    api
      .getSetting(KEY)
      .then((r) => setMax(String(r.value)))
      .catch(() => undefined);
  }, []);
  const loadTempKeep = useCallback(() => {
    api
      .getSetting(TEMP_KEEP_KEY)
      .then((r) => setTempKeep(String(r.value)))
      .catch(() => undefined);
  }, []);
  const loadUsage = useCallback(() => {
    setFailed(false);
    activityApi
      .filesUsage()
      .then((u) => {
        setUsage(u);
        setFailed(false);
      })
      .catch(() => setFailed(true));
  }, []);
  useEffect(() => {
    loadUsage();
    loadMax();
    loadTempKeep();
  }, [loadUsage, loadMax, loadTempKeep]);
  useSettingSync((c) => c.key === KEY, loadMax);
  useSettingSync((c) => c.key === TEMP_KEEP_KEY, loadTempKeep);
  return (
    <div data-testid="files-card">
      <Section title={t("system.files.title")} hint={t("system.files.maxHelp")}>
        {failed ? (
          <ErrorNote text={t("system.files.loadFailed")} retry={loadUsage} />
        ) : null}
        {!usage && !failed ? <Skeleton rows={2} /> : null}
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
        <FieldRow label={t("system.files.tempKeep")}>
          <TextField
            id="files-temp-keep"
            aria-label={t("system.files.tempKeep")}
            className="files-max"
            inputMode="numeric"
            value={tempKeep}
            onChange={(e) => setTempKeep(e.target.value)}
            onBlur={() => {
              const n = Number(tempKeep);
              if (Number.isInteger(n) && n >= 0 && n <= 720)
                void saving(
                  () => api.putSetting(TEMP_KEEP_KEY, n),
                  t("system.files.tempKeepSaved"),
                );
            }}
          />
        </FieldRow>
        <p className="sub">{t("system.files.tempKeepHelp")}</p>
      </Section>
    </div>
  );
}
