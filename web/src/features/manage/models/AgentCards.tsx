import { CircleAlert, CircleCheck, Terminal } from "lucide-react";
import { useEffect, useState } from "react";
import {
  type AgentTemplate,
  type AgentTest,
  ApiError,
  api,
} from "../../../lib/api";

function Result({ r }: { r: AgentTest }) {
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

/** The second row of the add dialog: one card per external agent. */
export function AgentCards({
  onClose,
  onFinish,
}: {
  onClose: () => void;
  onFinish: () => void;
}) {
  const [added, setAdded] = useState(false);
  const [agents, setAgents] = useState<AgentTemplate[]>([]);
  const [chosen, setChosen] = useState<string | null>(null);
  const [launch, setLaunch] = useState("");
  const [results, setResults] = useState<Record<string, AgentTest>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    api
      .agentTemplates()
      .then(setAgents)
      .catch(() => setError("讀不到外接 Agent 清單"));
  }, []);

  const current = agents.find((a) => a.kind === chosen);

  function pick(a: AgentTemplate) {
    setChosen(a.kind);
    setLaunch(a.command);
    setError("");
  }

  async function add(a: AgentTemplate) {
    setBusy(true);
    setError("");
    try {
      const p = await api.addAgent({
        mode: "agent",
        agent_kind: a.kind,
        launch: launch.trim() === a.command ? undefined : launch,
      });
      const r = await api.testAgent(p.id);
      setResults((all) => ({ ...all, [a.kind]: r }));
      setAdded(true);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "加不進去");
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="agents" aria-label="外接 Agent">
      <p className="meta">用你在這台主機上已經登入的訂閱聊天，只聊天。</p>
      <div className="agent-cards">
        {agents.map((a) => {
          const r = results[a.kind];
          return (
            <button
              type="button"
              key={a.kind}
              className={a.kind === chosen ? "agent-card on" : "agent-card"}
              aria-pressed={a.kind === chosen}
              onClick={() => pick(a)}
            >
              <Terminal size={16} />
              <b>{a.name}</b>
              {r ? <Result r={r} /> : <i>還沒加入</i>}
              {!r && a.downloads && <i>第一次會下載轉接器</i>}
              {r && r.state !== "ok" && (
                <small>
                  {r.state === "login"
                    ? `請在主機上執行 ${a.login}`
                    : r.message}
                </small>
              )}
            </button>
          );
        })}
      </div>
      {current && (
        <div className="agent-form">
          <details key={chosen}>
            <summary>進階</summary>
            <label className="field">
              <span>啟動指令</span>
              <input
                className="mono"
                value={launch}
                onChange={(e) => setLaunch(e.target.value)}
              />
            </label>
          </details>
        </div>
      )}
      {error && <p className="msg bad">{error}</p>}
      <div className="actions">
        <button
          type="button"
          className="btn"
          onClick={added ? onFinish : onClose}
        >
          {added ? "完成" : "取消"}
        </button>
        <button
          type="button"
          className="btn primary"
          disabled={busy || !current || !launch.trim()}
          onClick={() => current && add(current)}
        >
          加入並測試
        </button>
      </div>
    </section>
  );
}
