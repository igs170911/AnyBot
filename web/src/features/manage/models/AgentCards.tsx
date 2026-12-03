import { useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import {
  type AgentTemplate,
  type AgentTest,
  ApiError,
  api,
} from "../../../lib/api";
import { AgentCardGrid } from "../../../ui/AgentCards";
import { Disclosure } from "../../../ui/Disclosure";
import { FieldRow } from "../../../ui/FieldRow";
import { TextField } from "../../../ui/TextField";

/** State of the 外接 Agent tab; the dialog shows its buttons in its footer. */
export function useAgentAdd(enabled: boolean) {
  const [added, setAdded] = useState(false);
  const [agents, setAgents] = useState<AgentTemplate[]>([]);
  const [chosen, setChosen] = useState<string | null>(null);
  const [launch, setLaunch] = useState("");
  const [results, setResults] = useState<Record<string, AgentTest>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    if (!enabled) return;
    api
      .agentTemplates()
      .then(setAgents)
      .catch(() => setError(t("models.agent.loadFailed")));
  }, [enabled]);

  const current = agents.find((a) => a.kind === chosen);

  function pick(a: AgentTemplate) {
    setChosen(a.kind);
    setLaunch(a.command);
    setError("");
  }

  async function add(a: AgentTemplate, command: string) {
    setBusy(true);
    setError("");
    try {
      const p = await api.addAgent({
        mode: "agent",
        agent_kind: a.kind,
        launch: command.trim() === a.command ? undefined : command,
      });
      const r = await api.testAgent(p.id);
      setResults((all) => ({ ...all, [a.kind]: r }));
      setAdded(true);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("models.agent.addFailed"));
    } finally {
      setBusy(false);
    }
  }

  return {
    added,
    agents,
    chosen,
    launch,
    setLaunch,
    results,
    busy,
    error,
    current,
    pick,
    add,
  };
}

export type AgentAdd = ReturnType<typeof useAgentAdd>;

/** The second row of the add dialog: one card per external agent. */
export function AgentCards({ agent }: { agent: AgentAdd }) {
  useT();
  const { agents, chosen, launch, setLaunch, results, busy, error, current } =
    agent;
  return (
    <section className="agents" aria-label={t("models.agent.title")}>
      <p className="meta">{t("models.agent.intro")}</p>
      <AgentCardGrid
        agents={agents}
        chosen={chosen}
        results={results}
        onPick={agent.pick}
        onAct={(a) => void agent.add(a, a.command)}
        disabled={busy}
      />
      {current && (
        <div className="agent-form">
          <Disclosure key={chosen} title={t("models.agent.advanced")}>
            <FieldRow label={t("models.agent.launch")} stacked>
              <TextField
                className="mono"
                aria-label={t("models.agent.launch")}
                value={launch}
                onChange={(e) => setLaunch(e.target.value)}
              />
            </FieldRow>
          </Disclosure>
        </div>
      )}
      {error && <p className="msg bad">{error}</p>}
    </section>
  );
}
