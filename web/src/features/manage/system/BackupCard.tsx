import { useCallback, useEffect, useState } from "react";
import { useT } from "../../../i18n";
import { api, type Backups, backupUrl } from "../../../lib/api";
import { onServerEvent } from "../../../lib/eventStream";
import { useSettingSync } from "../../../lib/settingSync";
import { Button } from "../../../ui/Button";
import { Disclosure } from "../../../ui/Disclosure";
import { FieldRow } from "../../../ui/FieldRow";
import { Note } from "../../../ui/Note";
import { Section } from "../../../ui/Section";
import { TextField } from "../../../ui/TextField";
import { Toggle } from "../../../ui/Toggle";
import { saving } from "../../../ui/toastStore";
import { whenText } from "./backupTime";
import { RestoreDialog } from "./RestoreDialog";
import "./backup.css";

const KEYS = ["backup.auto", "backup.time", "backup.dir"];

/** How the last backup went: yellow when it failed or went to the default folder. */
function LastRun({ data }: { data: Backups }) {
  const t = useT();
  const last = data.last;
  if (!last) return <span className="sub">{t("backup.never")}</span>;
  const d = last.detail;
  const when = whenText(last.at_ms, false);
  return (
    <div className="sys-stack">
      {last.ok && d.name ? (
        <span className="sub" data-testid="backup-last">
          {t("backup.last", { when })}
          {" · "}
          <a href={backupUrl(d.name)} download={d.name}>
            {t("backup.download")}
          </a>
        </span>
      ) : null}
      {d.failed_dir ? (
        <Note>{t("backup.failedDir", { dir: d.failed_dir })}</Note>
      ) : null}
      {!last.ok ? (
        <Note>{t("backup.failed", { why: d.why ?? "" })}</Note>
      ) : null}
    </div>
  );
}

/** 「備份」 (FR-set-22 to 24): every day, now, restore; the time and folder folded away. */
export function BackupCard() {
  const t = useT();
  const [data, setData] = useState<Backups | null>(null);
  const [auto, setAuto] = useState(true);
  const [time, setTime] = useState("");
  const [dir, setDir] = useState("");
  const [busy, setBusy] = useState(false);
  const [restoring, setRestoring] = useState(false);

  const load = useCallback(() => {
    api
      .backups()
      .then(setData)
      .catch(() => undefined);
  }, []);
  const loadSettings = useCallback(() => {
    api.getSetting("backup.auto").then((r) => setAuto(r.value === true));
    api.getSetting("backup.time").then((r) => setTime(String(r.value)));
    api.getSetting("backup.dir").then((r) => setDir(String(r.value)));
  }, []);
  useEffect(() => {
    load();
    loadSettings();
  }, [load, loadSettings]);
  useSettingSync((c) => KEYS.includes(c.key), loadSettings);
  // a backup made by the timer or in another tab shows here too
  useEffect(
    () => onServerEvent((e) => e.kind.startsWith("backup.") && load()),
    [load],
  );

  async function now() {
    setBusy(true);
    await saving(() => api.backUpNow(), t("backup.done"));
    setBusy(false);
    load();
  }

  return (
    <div data-testid="backup-card">
      <Section title={t("backup.title")}>
        <FieldRow label={t("backup.auto")}>
          <div className="backup-auto">
            <Toggle
              label={t("backup.auto")}
              on={auto}
              onChange={(v) => {
                setAuto(v);
                void saving(
                  () => api.putSetting("backup.auto", v),
                  t("backup.autoSaved"),
                );
              }}
            />
            {data ? <LastRun data={data} /> : null}
          </div>
        </FieldRow>
        <FieldRow label="">
          <div className="backup-actions">
            <Button onClick={() => void now()} disabled={busy}>
              {t("backup.now")}
            </Button>
            <Button onClick={() => setRestoring(true)}>
              {t("backup.restore")}
            </Button>
          </div>
        </FieldRow>
        <Disclosure title={t("backup.more")}>
          <FieldRow label={t("backup.time")}>
            <TextField
              aria-label={t("backup.time")}
              type="time"
              value={time}
              onChange={(e) => setTime(e.target.value)}
              onBlur={() =>
                void saving(
                  () => api.putSetting("backup.time", time),
                  t("backup.timeSaved"),
                )
              }
            />
          </FieldRow>
          <FieldRow label={t("backup.dir")}>
            <TextField
              aria-label={t("backup.dir")}
              className="backup-dir"
              value={dir}
              placeholder={
                data ? t("backup.dirDefault", { dir: data.default_dir }) : ""
              }
              onChange={(e) => setDir(e.target.value)}
              onBlur={() =>
                void saving(
                  () => api.putSetting("backup.dir", dir.trim()),
                  t("backup.dirSaved"),
                ).then(load)
              }
            />
          </FieldRow>
        </Disclosure>
      </Section>
      {restoring && data ? (
        <RestoreDialog items={data.items} onClose={() => setRestoring(false)} />
      ) : null}
    </div>
  );
}
