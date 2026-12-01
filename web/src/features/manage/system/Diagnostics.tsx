import { useState } from "react";
import { ApiError, api } from "../../../lib/api";
import { freshId, useEvents } from "../../../lib/eventStream";

function eventText(body: unknown): string {
  if (typeof body === "object" && body !== null && "text" in body) {
    return String((body as { text: unknown }).text);
  }
  return "";
}

export function Diagnostics() {
  const { latest } = useEvents();
  const [error, setError] = useState("");

  async function send() {
    setError("");
    try {
      await api.testEvent(freshId(), `測試 ${new Date().toLocaleTimeString()}`);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "送不出去");
    }
  }

  return (
    <details className="diag">
      <summary>診斷</summary>
      <div className="diag-body">
        <button type="button" className="btn" onClick={send}>
          送一個測試事件
        </button>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <ol className="events" aria-label="最近事件">
          {latest.map((e) => (
            <li key={e.seq}>
              <span className="sub">#{e.seq}</span> {e.kind} {eventText(e.body)}
            </li>
          ))}
        </ol>
      </div>
    </details>
  );
}
