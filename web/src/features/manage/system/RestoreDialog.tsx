import { Upload } from "lucide-react";
import { useRef, useState } from "react";
import { useT } from "../../../i18n";
import { humanBytes } from "../../../lib/activityState";
import { ApiError, api, type Backup, UPLOADED } from "../../../lib/api";
import { Dialog } from "../../../ui/Dialog";
import { FieldRow } from "../../../ui/FieldRow";
import { Note } from "../../../ui/Note";
import { PickList } from "../../../ui/PickList";
import { RowButton } from "../../../ui/RowButton";
import { TextArea } from "../../../ui/TextArea";
import { whenText } from "./backupTime";
import { waitForReturn } from "./restart";

/**
 * 「還原」 (FR-set-24): pick a day or upload a file, read what it costs, then
 * restore and restart. Another computer's backup asks for its recovery key.
 */
export function RestoreDialog({
  items,
  onClose,
  reload = () => window.location.reload(),
}: {
  items: Backup[];
  onClose: () => void;
  /** After the restart (tests replace it). */
  reload?: () => void;
}) {
  const t = useT();
  const file = useRef<HTMLInputElement>(null);
  const [uploaded, setUploaded] = useState<Backup | null>(null);
  const [picked, setPicked] = useState<string | null>(items[0]?.name ?? null);
  const [needKey, setNeedKey] = useState(false);
  const [words, setWords] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const all = uploaded ? [uploaded, ...items] : items;
  const chosen = all.find((b) => b.name === picked) ?? null;
  const label = (b: Backup) =>
    b.name === UPLOADED
      ? t("backup.uploaded", { when: whenText(b.at_ms, false) })
      : whenText(b.at_ms, b.weekly);

  async function upload(f: File) {
    setError("");
    try {
      const b = await api.uploadBackup(f);
      setUploaded(b);
      setPicked(b.name);
      setNeedKey(false);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("backup.loadFailed"));
    }
  }

  async function go() {
    if (!chosen) return;
    setBusy(true);
    setError("");
    try {
      await api.restoreBackup(chosen.name, needKey ? words : undefined);
      await waitForReturn(reload);
    } catch (e) {
      setBusy(false);
      if (e instanceof ApiError && e.status === 409) {
        setNeedKey(true);
        return;
      }
      setError(e instanceof ApiError ? e.message : t("backup.loadFailed"));
    }
  }

  return (
    <Dialog
      title={t("backup.dialog")}
      onClose={onClose}
      confirm={{
        label: busy ? t("backup.busy") : t("backup.go"),
        onClick: () => void go(),
        disabled: busy || !chosen || (needKey && !words.trim()),
      }}
    >
      <div className="restore-body">
        {all.length === 0 ? <p className="sub">{t("backup.empty")}</p> : null}
        <PickList
          label={t("backup.list")}
          items={all.map((b) => ({
            key: b.name,
            text: label(b),
            side: humanBytes(b.bytes),
          }))}
          picked={picked}
          onPick={(k) => {
            setPicked(k);
            setNeedKey(false);
          }}
          extra={
            <RowButton
              className="restore-upload"
              onClick={() => file.current?.click()}
            >
              <Upload size={16} />
              <span className="sub">{t("backup.upload")}</span>
            </RowButton>
          }
        />
        <input
          ref={file}
          type="file"
          accept=".db,application/vnd.sqlite3,application/octet-stream"
          hidden
          data-testid="restore-file"
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (f) void upload(f);
            e.target.value = "";
          }}
        />
        {chosen ? (
          <Note>{t("backup.warn", { when: label(chosen) })}</Note>
        ) : null}
        {needKey ? (
          <FieldRow label={t("backup.words")} stacked>
            <p className="sub">{t("backup.needKey")}</p>
            <TextArea
              aria-label={t("backup.words")}
              rows={3}
              placeholder={t("backup.wordsPlaceholder")}
              value={words}
              onChange={(e) => setWords(e.target.value)}
            />
          </FieldRow>
        ) : null}
        {error ? (
          <p className="error" role="alert">
            {error}
          </p>
        ) : null}
      </div>
    </Dialog>
  );
}
