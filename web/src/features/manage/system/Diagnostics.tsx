import { useEffect, useState } from "react";
import { getLang, useT } from "../../../i18n";
import { ApiError, api, type Runtime } from "../../../lib/api";
import { freshId, useEvents } from "../../../lib/eventStream";
import { Button } from "../../../ui/Button";
import { FieldRow } from "../../../ui/FieldRow";
import { Section } from "../../../ui/Section";
import { JobsTable } from "./JobsTable";
import { RestartRow } from "./RestartRow";
import "./connection.css";
import { uptimeText } from "./uptime";

/** How often the row asks whether the check is done. */
const POLL_MS = 500;

function eventText(body: unknown): string {
  if (typeof body === "object" && body !== null && "text" in body) {
    return String((body as { text: unknown }).text);
  }
  return "";
}

/** 「資料庫」: run SQLite's own check on demand and say what it found. */
function DbCheckRow() {
  const t = useT();
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState("");
  async function check() {
    setBusy(true);
    setResult("");
    try {
      await api.dbCheck();
      let now = await api.dbChecked();
      while (now.running) {
        await new Promise((r) => setTimeout(r, POLL_MS));
        now = await api.dbChecked();
      }
      setResult(
        now.result?.ok
          ? t("system.diag.dbOk")
          : (now.result?.problems?.join(t("system.diag.sep")) ??
              t("system.diag.dbFailed")),
      );
    } catch (e) {
      setResult(e instanceof ApiError ? e.message : t("system.diag.dbFailed"));
    }
    setBusy(false);
  }
  return (
    <FieldRow label={t("system.diag.db")}>
      <div className="sys-stack">
        <Button onClick={() => void check()} disabled={busy}>
          {t(busy ? "system.diag.checking" : "system.diag.check")}
        </Button>
        {result && (
          <span className="sub" role="status">
            {result}
          </span>
        )}
      </div>
    </FieldRow>
  );
}

/** 「診斷」: how long it has run, database check, restart (FR-set-28); the version is in 「更新」 just above. */
export function Diagnostics() {
  const t = useT();
  const { latest } = useEvents();
  const [error, setError] = useState("");
  const [run, setRun] = useState<Runtime | null>(null);
  useEffect(() => {
    api
      .runtime()
      .then(setRun)
      .catch(() => {});
  }, []);

  async function send() {
    setError("");
    try {
      await api.testEvent(
        freshId(),
        t("system.diag.test", {
          time: new Date().toLocaleTimeString(getLang()),
        }),
      );
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("system.diag.sendFailed"));
    }
  }

  return (
    <Section title={t("system.diag.title")}>
      {run && (
        <FieldRow label={t("system.diag.uptime")}>
          <span>{uptimeText(run.uptime_secs)}</span>
        </FieldRow>
      )}
      <DbCheckRow />
      <JobsTable />
      <RestartRow />
      <div className="diag-body">
        <Button onClick={send}>{t("system.diag.send")}</Button>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <ol className="events" aria-label={t("system.diag.recent")}>
          {latest.map((e) => (
            <li key={e.seq}>
              <span className="sub">#{e.seq}</span> {e.kind} {eventText(e.body)}
            </li>
          ))}
        </ol>
      </div>
    </Section>
  );
}
