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
import { reasonOf, saving, savingShown, toast } from "../../../ui/toastStore";
import { whenText } from "./backupTime";
import { RestoreDialog } from "./RestoreDialog";
import "./backup.css";

/** How often the card asks whether a running backup is done. */
const POLL_MS = 1000;
const KEYS = ["backup.auto", "backup.time", "backup.dir"];

/**
 * The newest backup (with its download), and in yellow when the last run
 * failed or went to the default folder. The newest file counts, not the last
 * event: a restored database does not know the backups made after it.
 */
function LastRun({ data }: { data: Backups }) {
  const t = useT();
  const newest = data.items[0];
  const d = data.last?.detail ?? {};
  return (
    <div className="sys-stack">
      {newest ? (
        <span className="sub" data-testid="backup-last">
          {t("backup.last", { when: whenText(newest.at_ms, false) })}
          {" · "}
          <a href={backupUrl(newest.name)} download={newest.name}>
            {t("backup.download")}
          </a>
        </span>
      ) : (
        <span className="sub">{t("backup.never")}</span>
      )}
      {d.failed_dir ? (
        <Note>{t("backup.failedDir", { dir: d.failed_dir })}</Note>
      ) : null}
      {data.last && !data.last.ok ? (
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
  const [starting, setStarting] = useState(false);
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

  // it goes on after a reload or in another tab too: the server says when it is over
  useEffect(() => {
    if (!data?.running) return;
    const again = setTimeout(load, POLL_MS);
    return () => clearTimeout(again);
  }, [data, load]);
  const busy = starting || data?.running === true;

  // the 「上次」 line is the answer; only one that could not be started gets a toast
  async function now() {
    setStarting(true);
    try {
      await api.backUpNow();
      setData(await api.backups());
    } catch (e) {
      toast.failed(reasonOf(e), () => void now());
    }
    setStarting(false);
  }

  return (
    <div data-testid="backup-card">
      <Section
        title={t("backup.title")}
        action={
          <div className="backup-actions">
            <Button size="sm" onClick={() => void now()} disabled={busy}>
              {t(busy ? "backup.running" : "backup.now")}
            </Button>
            <Button size="sm" onClick={() => setRestoring(true)}>
              {t("backup.restore")}
            </Button>
          </div>
        }
      >
        <FieldRow label={t("backup.auto")}>
          <div className="backup-auto">
            <Toggle
              label={t("backup.auto")}
              on={auto}
              onChange={(v) => {
                void savingShown(
                  () => api.putSetting("backup.auto", v),
                  { show: () => setAuto(v), back: () => setAuto(!v) },
                  t("backup.autoSaved"),
                );
              }}
            />
            {data ? <LastRun data={data} /> : null}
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
