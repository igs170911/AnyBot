import { Eye, MessageSquare, Pencil, Send, Terminal } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useT } from "../../i18n";
import { activityApi, type Task, type TaskStep } from "../../lib/activityApi";
import {
  type DidGroups,
  durationText,
  groupSteps,
  tokensText,
  usd,
} from "../../lib/activityState";
import { ApiError } from "../../lib/api";
import { Button } from "../../ui/Button";
import { ErrorNote } from "../../ui/ErrorNote";
import { Skeleton } from "../../ui/Skeleton";

const KINDS = [
  { key: "read", Icon: Eye, label: "tasks.did.read" },
  { key: "write", Icon: Pencil, label: "tasks.did.wrote" },
  { key: "run", Icon: Terminal, label: "tasks.did.ran" },
  { key: "send", Icon: Send, label: "tasks.did.sent" },
] as const;

function Did({ groups }: { groups: DidGroups }) {
  const t = useT();
  return (
    <>
      {KINDS.map(({ key, Icon, label }) => {
        const list: TaskStep[] = groups[key];
        if (list.length === 0) return null;
        return (
          <section key={key} className="td-kind" aria-label={t(label)}>
            <h4>
              <Icon size={14} />
              {t(label)}
              <span className="td-n">{list.length}</span>
            </h4>
            <ul>
              {list.map((s) => (
                <li key={`${s.seq}`} data-outcome={s.outcome}>
                  <code>{s.target || s.name}</code>
                  {s.outcome === "failed" || s.outcome === "denied" ? (
                    <span className="td-bad">
                      {t(
                        `tasks.outcome.${s.outcome}` as "tasks.outcome.failed",
                      )}
                    </span>
                  ) : null}
                </li>
              ))}
            </ul>
          </section>
        );
      })}
    </>
  );
}

/** What a task did: what it looked at, changed, ran and sent, and what it cost. */
export function TaskDetail({ task }: { task: Task }) {
  const t = useT();
  const [steps, setSteps] = useState<TaskStep[] | null>(null);
  const [error, setError] = useState("");
  const load = useCallback(() => {
    setError("");
    let live = true;
    activityApi
      .task(task.id)
      .then((r) => {
        if (!live) return;
        setSteps(r.steps);
        setError("");
      })
      .catch(
        (e) =>
          live &&
          setError(e instanceof ApiError ? e.message : t("tasks.loadFailed")),
      );
    return () => {
      live = false;
    };
  }, [task.id, t]);
  useEffect(load, [load]);
  const groups = groupSteps(steps ?? []);
  const none = steps !== null && task.steps === 0;
  const took = (task.ended_ms ?? task.last_ms) - task.started_ms;
  return (
    <section className="td" aria-label={t("tasks.did.title")}>
      {error ? <ErrorNote text={error} retry={load} /> : null}
      {steps === null && !error ? <Skeleton rows={2} /> : null}
      {none ? <p className="sub">{t("tasks.did.none")}</p> : null}
      <Did groups={groups} />
      <p className="td-sum">
        {task.failed > 0 ? (
          <span>{t("tasks.did.failed", { n: task.failed })}</span>
        ) : null}
        <span>{t("tasks.took", { t: durationText(Math.max(took, 0)) })}</span>
        <span>
          {t("tasks.tokens", { n: tokensText(task.input + task.output) })}
        </span>
        <span>
          {task.cost === null
            ? t("tasks.noPrice")
            : t("tasks.cost", { cost: usd(task.cost) })}
        </span>
      </p>
      <Button
        size="sm"
        onClick={() => {
          window.location.hash = `#/chat/${task.bot_id}/${task.thread_id}/${task.id}`;
        }}
      >
        <MessageSquare size={14} />
        {t("tasks.openChat")}
      </Button>
    </section>
  );
}
