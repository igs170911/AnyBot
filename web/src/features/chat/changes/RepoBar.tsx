import { GitBranch } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../../i18n";
import { api } from "../../../lib/api";
import { changesApi } from "../../../lib/api/changes";
import { type Pull, repoApi } from "../../../lib/api/repo";
import { Button } from "../../../ui/Button";
import { StatusPill } from "../../../ui/StatusPill";
import { Tag } from "../../../ui/Tag";
import { reasonOf, toast } from "../../../ui/toastStore";
import { CommitDialog } from "./CommitDialog";
import { PullDialog } from "./PullDialog";
import { useRepo } from "./useRepo";

/** What a dialog starts with. */
type Asked =
  | { what: "commit"; title: string; ticked: string[] }
  | { what: "pull"; title: string };

/** Files the Bot changed in this conversation; none when that is not known. */
const botsFiles = (threadId: number) =>
  changesApi
    .changes(threadId, "start")
    .then((c) => c.files.flatMap((f) => (f.was ? [f.path, f.was] : [f.path])))
    .catch((): string[] => []);

/** The branch the conversation is on, with 「commit」, 「開 PR」 and how the checks go. Not there without git. */
export function RepoBar({ threadId }: { threadId: number }) {
  useT();
  const { repo, pull, setPull, reload } = useRepo(threadId);
  const [asked, setAsked] = useState<Asked | null>(null);
  const [busy, setBusy] = useState(false);
  if (!repo) return null;
  const close = () => setAsked(null);
  const title = () =>
    api
      .threadById(threadId)
      .then((th) => th.title)
      .catch(() => "");

  const askCommit = async () => {
    setBusy(true);
    const [name, bots] = await Promise.all([title(), botsFiles(threadId)]);
    const ticked = repo.own
      ? repo.files
      : repo.files.filter((f) => bots.includes(f));
    setBusy(false);
    setAsked({ what: "commit", title: name, ticked });
  };
  const askPull = async () => {
    const one = repo.commits.length === 1 ? repo.commits[0] : await title();
    setAsked({ what: "pull", title: one || repo.commits[0] });
  };
  const send = async (name: string, body: string) => {
    setBusy(true);
    try {
      setPull(await repoApi.propose(threadId, name, body));
      // what is left to push is known before the buttons are back
      await reload();
      close();
      toast.done(t("changes.pushed"));
    } catch (e) {
      toast.problem(t("changes.pullFailed", { why: reasonOf(e) }));
    }
    setBusy(false);
  };

  const open = pull?.state === "open";
  const more = repo.commits.length > 0 && !!repo.github && repo.unpushed > 0;
  return (
    <div className="repo-bar">
      <span
        className="repo-branch"
        title={
          repo.branch
            ? t("changes.onBranch", { name: repo.branch })
            : t("changes.noBranch")
        }
      >
        <GitBranch size={16} aria-hidden="true" />
        {repo.branch ?? t("changes.noBranch")}
        {repo.own ? <Tag>{t("code.own")}</Tag> : null}
      </span>
      {pull ? <PullLink pull={pull} /> : null}
      {repo.files.length > 0 ? (
        <Button disabled={busy} onClick={() => void askCommit()}>
          {t("changes.commit")}
        </Button>
      ) : null}
      {more && open ? (
        <Button disabled={busy} onClick={() => void send(repo.commits[0], "")}>
          {t("changes.push", { n: repo.unpushed })}
        </Button>
      ) : more ? (
        <Button disabled={busy} onClick={() => void askPull()}>
          {t("changes.openPull")}
        </Button>
      ) : null}
      {pull && pull.number === null ? (
        <p className="sub">
          {t("changes.whyByHand")} {pull.why}
        </p>
      ) : null}
      {asked?.what === "commit" ? (
        <CommitDialog
          threadId={threadId}
          title={asked.title}
          files={repo.files}
          ticked={asked.ticked}
          close={close}
          done={() => {
            close();
            void reload();
          }}
        />
      ) : null}
      {asked?.what === "pull" ? (
        <PullDialog
          title={asked.title}
          repo={repo}
          busy={busy}
          close={close}
          send={(name, body) => void send(name, body)}
        />
      ) : null}
    </div>
  );
}

function PullLink({ pull }: { pull: Pull }) {
  return (
    <span className="repo-pull">
      <a href={pull.url} target="_blank" rel="noopener noreferrer">
        {pull.number === null
          ? t("changes.pullByHand")
          : t("changes.pull", { n: pull.number })}
      </a>
      <Checks pull={pull} />
    </span>
  );
}

function Checks({ pull }: { pull: Pull }) {
  const { passed, failed, pending } = pull.checks;
  if (pull.state === "merged")
    return <StatusPill status="ok">{t("changes.merged")}</StatusPill>;
  if (pull.state === "closed")
    return <StatusPill status="untested">{t("changes.closed")}</StatusPill>;
  if (failed > 0)
    return (
      <StatusPill status="error">
        {t("changes.checksBad", { n: failed })}
      </StatusPill>
    );
  if (pending > 0)
    return <StatusPill status="running">{t("changes.checking")}</StatusPill>;
  if (passed > 0)
    return <StatusPill status="ok">{t("changes.checksOk")}</StatusPill>;
  return null;
}
