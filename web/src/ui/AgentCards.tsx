import { CircleAlert, CircleCheck, Terminal } from "lucide-react";
import type { AgentTemplate, AgentTest } from "../lib/api";

/** What a test of an external agent found, in a few words. */
export function AgentResult({ r }: { r: AgentTest }) {
  const text: Record<AgentTest["state"], string> = {
    missing: "沒安裝",
    login: "沒登入",
    ok: "可以用 · C 級",
    error: "出錯了",
  };
  return (
    <span className={r.state === "ok" ? "msg ok" : "msg bad"}>
      {r.state === "ok" ? <CircleCheck size={14} /> : <CircleAlert size={14} />}
      {text[r.state]}
    </span>
  );
}

/** One card per external agent; choosing is up to the page that shows them. */
export function AgentCardGrid({
  agents,
  chosen,
  results,
  disabled = false,
  onPick,
}: {
  agents: AgentTemplate[];
  chosen: string | null;
  results: Record<string, AgentTest>;
  disabled?: boolean;
  onPick: (a: AgentTemplate) => void;
}) {
  return (
    <div className="agent-cards">
      {agents.map((a) => {
        const r = results[a.kind];
        return (
          <button
            type="button"
            key={a.kind}
            className={a.kind === chosen ? "agent-card on" : "agent-card"}
            aria-pressed={a.kind === chosen}
            disabled={disabled}
            onClick={() => onPick(a)}
          >
            <Terminal size={16} />
            <b>{a.name}</b>
            {r ? <AgentResult r={r} /> : <i className="sub">還沒加入</i>}
            {!r && a.downloads && <i className="sub">第一次會下載轉接器</i>}
            {r && r.state !== "ok" && (
              <small className="sub">
                {r.state === "login" ? `請在主機上執行 ${a.login}` : r.message}
              </small>
            )}
          </button>
        );
      })}
    </div>
  );
}
