import { CircleAlert, CircleCheck, LogIn, Plus, RefreshCw } from "lucide-react";
import { t, useT } from "../i18n";
import type { AgentTemplate, AgentTest } from "../lib/api";
import { BrandLogo } from "./BrandLogo";

/** What a test of an external agent found, in a few words. */
export function AgentResult({ r }: { r: AgentTest }) {
  useT();
  const text: Record<AgentTest["state"], string> = {
    missing: t("ui.agent.missing"),
    login: t("ui.agent.login"),
    ok: t("ui.agent.okLevel", { level: r.level }),
    error: t("ui.agent.error"),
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
  if (noNode(a, r)) return { tone: "bad", text: t("ui.agent.noNode") };
  if (!r) {
    return a.installed
      ? { tone: "amber", text: t("ui.agent.installed") }
      : { tone: "", text: t("ui.agent.missing") };
  }
  return {
    ok: { tone: "ok", text: t("ui.agent.ok") },
    login: { tone: "bad", text: t("ui.agent.login") },
    missing: { tone: "", text: t("ui.agent.missing") },
    error: { tone: "bad", text: t("ui.agent.error") },
  }[r.state] as Pill;
}

/** Its own program is here, so what is missing is the Node.js its adapter runs on. */
function noNode(a: AgentTemplate, r: AgentTest | undefined): boolean {
  return r?.state === "missing" && a.installed && a.downloads;
}

function Hint({ a, r }: { a: AgentTemplate; r: AgentTest | undefined }) {
  useT();
  if (!r) {
    return (
      <>
        <span className="hint">
          {a.installed ? t("ui.agent.foundPre") : t("ui.agent.notFoundPre")}{" "}
          <code>{a.program}</code>
          {a.installed ? t("ui.agent.foundPost") : t("ui.agent.notFoundPost")}
        </span>
        {a.downloads && (
          <small className="hint">{t("ui.agent.downloads")}</small>
        )}
      </>
    );
  }
  if (noNode(a, r)) {
    return (
      <span className="hint">{t("ui.agent.noNodeHint", { name: a.name })}</span>
    );
  }
  if (r.state === "ok") {
    const what = {
      A: t("ui.agent.whatA"),
      B: t("ui.agent.whatB"),
      C: t("ui.agent.whatC"),
    }[r.level];
    return (
      <span className="hint">
        {t("ui.agent.addedOk", { level: r.level, what })}
      </span>
    );
  }
  if (r.state === "login") {
    return (
      <span className="hint">
        {t("ui.agent.runLoginPre")} <code>{a.login}</code>{" "}
        {t("ui.agent.runLoginPost")}
      </span>
    );
  }
  return <span className="hint">{r.message}</span>;
}

function actionOf(r: AgentTest | undefined, installed: boolean) {
  if (r?.state === "ok")
    return { text: t("ui.agent.retest"), Icon: CircleCheck };
  if (r?.state === "login") return { text: t("ui.agent.again"), Icon: LogIn };
  if (r) return { text: t("ui.agent.again"), Icon: RefreshCw };
  return { text: t("ui.agent.add"), Icon: Plus, off: !installed };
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
  useT();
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
