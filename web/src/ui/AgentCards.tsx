import { CircleAlert, CircleCheck, LogIn, Plus, RefreshCw } from "lucide-react";
import type { AgentTemplate, AgentTest } from "../lib/api";
import { BrandLogo } from "./BrandLogo";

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

type Pill = { tone: "ok" | "bad" | "amber" | ""; text: string };

/** The state pill of a card: what was just tested, or what the host has. */
function pillOf(a: AgentTemplate, r: AgentTest | undefined): Pill {
  if (!r) {
    return a.installed
      ? { tone: "amber", text: "已安裝" }
      : { tone: "", text: "沒安裝" };
  }
  return {
    ok: { tone: "ok", text: "可以用" },
    login: { tone: "bad", text: "沒登入" },
    missing: { tone: "", text: "沒安裝" },
    error: { tone: "bad", text: "出錯了" },
  }[r.state] as Pill;
}

function Hint({ a, r }: { a: AgentTemplate; r: AgentTest | undefined }) {
  if (!r) {
    return (
      <>
        <span className="hint">
          {a.installed ? "在主機上找到" : "主機上找不到"}{" "}
          <code>{a.program}</code>
          {a.installed ? "，還沒加入。" : " 指令。"}
        </span>
        {a.downloads && <small className="hint">第一次會下載轉接器</small>}
      </>
    );
  }
  if (r.state === "ok") {
    return <span className="hint">已加入，剛剛測試過。C 級（只聊天）。</span>;
  }
  if (r.state === "login") {
    return (
      <span className="hint">
        請在主機上執行 <code>{a.login}</code>
      </span>
    );
  }
  return <span className="hint">{r.message}</span>;
}

function actionOf(r: AgentTest | undefined, installed: boolean) {
  if (r?.state === "ok") return { text: "重新測試", Icon: CircleCheck };
  if (r?.state === "login") return { text: "再測一次", Icon: LogIn };
  if (r) return { text: "再測一次", Icon: RefreshCw };
  return { text: "加入", Icon: Plus, off: !installed };
}

/** One card per external agent; choosing is up to the page that shows them. */
export function AgentCardGrid({
  agents,
  chosen,
  results,
  disabled = false,
  onPick,
  onAct,
}: {
  agents: AgentTemplate[];
  chosen: string | null;
  results: Record<string, AgentTest>;
  disabled?: boolean;
  onPick: (a: AgentTemplate) => void;
  /** The button at the foot of a card (add, or test again); no button when missing. */
  onAct?: (a: AgentTemplate) => void;
}) {
  return (
    <div className="agent-cards">
      {agents.map((a) => {
        const r = results[a.kind];
        const pill = pillOf(a, r);
        const act = actionOf(r, a.installed);
        const off = !r && !a.installed;
        return (
          <div
            key={a.kind}
            className={`agent-card${a.kind === chosen ? " on" : ""}${off ? " off" : ""}`}
          >
            <button
              type="button"
              className="agent-pick"
              aria-pressed={a.kind === chosen}
              disabled={disabled}
              onClick={() => onPick(a)}
            >
              <BrandLogo size={40} kind={a.kind} />
              <b>{a.name}</b>
              <span className={`pill ${pill.tone}`}>{pill.text}</span>
              <Hint a={a} r={r} />
            </button>
            {onAct && (
              <button
                type="button"
                className={
                  !r
                    ? "btn act primary"
                    : r.state === "ok"
                      ? "btn act outline"
                      : "btn act"
                }
                disabled={disabled || act.off}
                onClick={() => onAct(a)}
              >
                <act.Icon size={14} />
                {act.text}
              </button>
            )}
          </div>
        );
      })}
    </div>
  );
}
