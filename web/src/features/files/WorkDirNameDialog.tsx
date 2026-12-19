import { useState } from "react";
import { useT } from "../../i18n";
import { activityApi } from "../../lib/activityApi";
import { ApiError } from "../../lib/api";
import { isEnter } from "../../lib/ime";
import { Dialog } from "../../ui/Dialog";
import { FieldRow } from "../../ui/FieldRow";
import { TextField } from "../../ui/TextField";
import { toast } from "../../ui/toastStore";

type Mode =
  | { kind: "mkdir"; dir: string }
  | { kind: "rename"; path: string; current: string };

/** Create a subfolder or rename an item in a Bot's work folder. */
export function WorkDirNameDialog({
  bot,
  machine,
  mode,
  onClose,
  onDone,
}: {
  bot: number;
  machine: string;
  mode: Mode;
  onClose: () => void;
  onDone: () => void;
}) {
  const t = useT();
  const [name, setName] = useState(mode.kind === "rename" ? mode.current : "");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  const trimmed = name.trim();
  const unchanged = mode.kind === "rename" && name === mode.current;
  const disabled = busy || !trimmed || unchanged;

  async function submit() {
    if (disabled) return;
    setBusy(true);
    setError("");
    try {
      if (mode.kind === "mkdir") {
        await activityApi.workdirMkdir(bot, mode.dir, name, machine);
        toast.done(t("outputs.work.created", { name }));
      } else {
        await activityApi.workdirRename(bot, mode.path, name, machine);
        toast.done(t("outputs.work.renamed", { name }));
      }
      onDone();
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("err.workdir_op_failed"));
    } finally {
      setBusy(false);
    }
  }

  const title =
    mode.kind === "mkdir"
      ? t("outputs.work.newFolder")
      : t("outputs.work.renameItem", { name: mode.current });

  return (
    <Dialog
      title={title}
      onClose={onClose}
      confirm={{
        label: t("common.confirm"),
        disabled,
        onClick: () => void submit(),
      }}
    >
      <FieldRow label={t("outputs.work.nameLabel")} stacked>
        <TextField
          aria-label={t("outputs.work.nameLabel")}
          placeholder={
            mode.kind === "mkdir" ? t("outputs.work.folderHint") : undefined
          }
          value={name}
          onChange={(e) => {
            setName(e.target.value);
            if (error) setError("");
          }}
          onKeyDown={(e) => {
            if (isEnter(e)) void submit();
          }}
        />
        {error ? <p className="wd-field-err">{error}</p> : null}
      </FieldRow>
    </Dialog>
  );
}
