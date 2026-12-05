import { useState } from "react";
import { useT } from "../../../i18n";
import { ApiError, api } from "../../../lib/api";
import { freshId, useEvents } from "../../../lib/eventStream";
import { Button } from "../../../ui/Button";
import { Section } from "../../../ui/Section";
import { RestartRow } from "./RestartRow";

function eventText(body: unknown): string {
  if (typeof body === "object" && body !== null && "text" in body) {
    return String((body as { text: unknown }).text);
  }
  return "";
}

export function Diagnostics() {
  const t = useT();
  const { latest } = useEvents();
  const [error, setError] = useState("");

  async function send() {
    setError("");
    try {
      await api.testEvent(
        freshId(),
        t("system.diag.test", { time: new Date().toLocaleTimeString() }),
      );
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("system.diag.sendFailed"));
    }
  }

  return (
    <Section title={t("system.diag.title")}>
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
