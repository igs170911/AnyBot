import { useState } from "react";
import { t } from "../../../i18n";
import { repoApi } from "../../../lib/api/repo";
import { Dialog } from "../../../ui/Dialog";
import { FieldRow } from "../../../ui/FieldRow";
import { TextArea } from "../../../ui/TextArea";
import { reasonOf, toast } from "../../../ui/toastStore";
import { PickFiles } from "./PickFiles";

/** 「commit」: the words, and which files go in. What the person changed is only in it when ticked. */
export function CommitDialog(props: {
  threadId: number;
  title: string;
  files: string[];
  ticked: string[];
  close: () => void;
  done: () => void;
}) {
  const { threadId, files, close, done } = props;
  const [message, setMessage] = useState(props.title);
  const [picked, setPicked] = useState(props.ticked);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const go = async () => {
    setBusy(true);
    try {
      await repoApi.commit(threadId, message, picked);
      toast.done(t("changes.committed", { n: picked.length }));
      done();
    } catch (e) {
      setError(t("changes.commitFailed", { why: reasonOf(e) }));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={t("changes.commitTitle")}
      onClose={close}
      confirm={{
        label: t("changes.commit"),
        onClick: () => void go(),
        disabled: busy || picked.length === 0 || !message.trim(),
      }}
    >
      <FieldRow stacked label={t("changes.message")}>
        <TextArea
          aria-label={t("changes.message")}
          rows={2}
          value={message}
          error={error || undefined}
          onChange={(e) => setMessage(e.target.value)}
        />
      </FieldRow>
      <FieldRow stacked label={t("changes.pickFiles")}>
        <PickFiles
          label={t("changes.pickFiles")}
          files={files}
          picked={picked}
          onChange={setPicked}
        />
      </FieldRow>
      {props.ticked.length < files.length ? (
        <p className="sub">{t("changes.notBots")}</p>
      ) : null}
    </Dialog>
  );
}
