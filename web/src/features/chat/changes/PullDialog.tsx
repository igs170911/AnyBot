import { useState } from "react";
import { t } from "../../../i18n";
import type { RepoState } from "../../../lib/api/repo";
import { Dialog } from "../../../ui/Dialog";
import { FieldRow } from "../../../ui/FieldRow";
import { TextArea } from "../../../ui/TextArea";
import { TextField } from "../../../ui/TextField";

/** 「開 PR」: where the commits go, and what the pull request says. */
export function PullDialog(props: {
  title: string;
  repo: RepoState;
  busy: boolean;
  close: () => void;
  send: (title: string, body: string) => void;
}) {
  const { repo, busy, close, send } = props;
  const [title, setTitle] = useState(props.title);
  const [body, setBody] = useState(
    repo.commits.map((c) => `- ${c}`).join("\n"),
  );
  return (
    <Dialog
      title={t("changes.pullTitle")}
      onClose={close}
      confirm={{
        label: t("changes.openPull"),
        onClick: () => send(title, body),
        disabled: busy || !title.trim(),
      }}
    >
      <p>
        {t("changes.pullTo", {
          n: repo.commits.length,
          repo: repo.github ?? "",
          base: repo.base ?? "",
        })}
      </p>
      <FieldRow stacked label={t("changes.pullName")}>
        <TextField
          aria-label={t("changes.pullName")}
          value={title}
          onChange={(e) => setTitle(e.target.value)}
        />
      </FieldRow>
      <FieldRow stacked label={t("changes.pullBody")}>
        <TextArea
          aria-label={t("changes.pullBody")}
          rows={5}
          value={body}
          onChange={(e) => setBody(e.target.value)}
        />
      </FieldRow>
    </Dialog>
  );
}
