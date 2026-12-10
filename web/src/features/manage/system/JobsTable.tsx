import { useEffect, useState } from "react";
import { getLang, type Key, useT } from "../../../i18n";
import { api, type JobRow } from "../../../lib/api";
import { FieldRow } from "../../../ui/FieldRow";

const KINDS = ["flow", "backup", "update_check"];

function when(ms: number): string {
  return new Date(ms).toLocaleString(getLang());
}

/** 「背景工作」: the job table, each job's next run and last result (ARCH-8), read only. */
export function JobsTable() {
  const t = useT();
  const [jobs, setJobs] = useState<JobRow[] | null>(null);
  useEffect(() => {
    api
      .jobs()
      .then((r) => setJobs(r.jobs))
      .catch(() => {});
  }, []);
  if (jobs === null) return null;
  const result = (j: JobRow) => {
    if (j.last_ms === null) return t("system.diag.jobNever");
    const time = when(j.last_ms);
    return j.fails > 0
      ? t("system.diag.jobFailed", { time, n: j.fails })
      : t("system.diag.jobOk", { time });
  };
  const next = (j: JobRow) => {
    if (j.paused) return t("system.diag.jobPaused");
    return j.next_ms === null
      ? t("system.diag.jobNone")
      : t("system.diag.jobNext", { time: when(j.next_ms) });
  };
  return (
    <FieldRow label={t("system.diag.jobs")} stacked>
      {jobs.length === 0 ? (
        <span className="sub">{t("system.diag.jobsNone")}</span>
      ) : (
        <ul className="jobs" aria-label={t("system.diag.jobs")}>
          {jobs.map((j) => (
            <li key={`${j.kind}-${j.ref_id}`}>
              {KINDS.includes(j.kind)
                ? t(`system.diag.kind.${j.kind}` as Key)
                : j.kind}
              {j.name ? ` ${j.name}` : ""}
              <span className="sub">
                {" "}
                · {next(j)} · {result(j)}
              </span>
            </li>
          ))}
        </ul>
      )}
    </FieldRow>
  );
}
