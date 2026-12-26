import { useState } from "react";
import { t } from "../../i18n";
import { type Project, projectsApi } from "../../lib/api/projects";
import { Dialog } from "../../ui/Dialog";
import { FieldRow } from "../../ui/FieldRow";
import { TextField } from "../../ui/TextField";
import { reasonOf, toast } from "../../ui/toastStore";

/** The command that runs whenever a Bot is done changing the project. */
export function AfterDialog(props: {
  project: Project;
  close: () => void;
  done: () => void;
}) {
  const { project, close, done } = props;
  const [command, setCommand] = useState(project.check ?? "");
  const [error, setError] = useState("");
  const save = async () => {
    try {
      await projectsApi.setCheck(project.dir, command);
      toast.done(t("ui.toast.saved"));
      done();
      close();
    } catch (e) {
      setError(reasonOf(e));
    }
  };
  return (
    <Dialog
      title={t("code.afterTitle")}
      onClose={close}
      confirm={{ label: t("common.save"), onClick: () => void save() }}
    >
      <FieldRow stacked label={t("code.afterLabel")} hint={t("code.afterHint")}>
        <TextField
          aria-label={t("code.afterLabel")}
          value={command}
          placeholder={t("code.afterExample")}
          error={error || undefined}
          onChange={(e) => setCommand(e.target.value)}
        />
      </FieldRow>
    </Dialog>
  );
}
