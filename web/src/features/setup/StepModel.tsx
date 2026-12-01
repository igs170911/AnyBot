import { CircleCheck, CloudCog, Cpu, Terminal } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useState } from "react";
import {
  type AgentTemplate,
  type AgentTest,
  ApiError,
  api,
  type Provider,
  type ProviderTemplate,
  type TestResult,
} from "../../lib/api";
import { AgentCardGrid } from "../../ui/AgentCards";
import { Segmented } from "../../ui/Segmented";
import { TestLine } from "./AddressRow";
import { SetupNav } from "./SetupFrame";
import { CLOUD_NAMES, canNext, hostOf, type Way } from "./setupState";

type Scan =
  | { state: "scanning" }
  | { state: "none" }
  | { state: "found"; url: string };

function Row({
  icon,
  title,
  hint,
  open,
  passed,
  toggle,
  children,
}: {
  icon: ReactNode;
  title: string;
  hint: string;
  open: boolean;
  passed: boolean;
  toggle: () => void;
  children: ReactNode;
}) {
  return (
    <li className={open ? "setup-row open" : "setup-row"}>
      <button
        type="button"
        className="setup-row-head"
        aria-expanded={open}
        onClick={toggle}
      >
        {icon}
        <b>{title}</b>
        <span>{hint}</span>
        {passed && (
          <CircleCheck className="tick" size={20} aria-label="測試通過" />
        )}
      </button>
      {open && <div className="setup-row-body">{children}</div>}
    </li>
  );
}

/** Step 2: connect one model service; it is saved when "下一步" is pressed. */
export function StepModel({ next }: { next: () => void }) {
  const [saved, setSaved] = useState<Provider[] | null>(null);
  const [way, setWay] = useState<Way | null>(null);
  const [open, setOpen] = useState<Way | null>(null);
  const [passed, setPassed] = useState<Partial<Record<Way, boolean>>>({});
  const [scan, setScan] = useState<Scan>({ state: "scanning" });
  const [ollamaUrl, setOllamaUrl] = useState("");
  const [found, setFound] = useState<TestResult | null>(null);
  const [templates, setTemplates] = useState<ProviderTemplate[]>([]);
  const [cloud, setCloud] = useState("OpenAI");
  const [key, setKey] = useState("");
  /** An address typed over the template's; null keeps the template's. */
  const [cloudUrl, setCloudUrl] = useState<string | null>(null);
  const [agents, setAgents] = useState<AgentTemplate[]>([]);
  const [agentPick, setAgentPick] = useState<string | null>(null);
  const [agentSaved, setAgentSaved] = useState<number | null>(null);
  const [results, setResults] = useState<Record<string, AgentTest>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const mark = useCallback(
    (w: Way, ok: boolean) => setPassed((p) => ({ ...p, [w]: ok })),
    [],
  );

  useEffect(() => {
    api
      .providers()
      .then(setSaved)
      .catch(() => setSaved([]));
    api
      .providerTemplates()
      .then((t) => setTemplates(t.filter((x) => CLOUD_NAMES.includes(x.name))))
      .catch(() => {});
    api
      .agentTemplates()
      .then(setAgents)
      .catch(() => {});
    api
      .ollamaScan()
      .then(async (urls) => {
        const url = urls[0];
        if (!url) return setScan({ state: "none" });
        setScan({ state: "found", url });
        setOllamaUrl(url);
        const r = await api.testAddress(url, "openai").catch(() => null);
        setFound(r);
        mark("ollama", r?.ok === true);
        if (r?.ok) setWay((w) => w ?? "ollama");
      })
      .catch(() => setScan({ state: "none" }));
  }, [mark]);

  async function pickAgent(a: AgentTemplate) {
    setBusy(true);
    setError("");
    setAgentPick(a.kind);
    mark("agent", false);
    try {
      if (agentSaved !== null) await api.deleteProvider(agentSaved);
      setAgentSaved(null);
      const p = await api.addAgent({ mode: "agent", agent_kind: a.kind });
      const r = await api.testAgent(p.id);
      setResults((all) => ({ ...all, [a.kind]: r }));
      if (r.state === "ok") setAgentSaved(p.id);
      else await api.deleteProvider(p.id);
      mark("agent", r.state === "ok");
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "測試失敗");
    } finally {
      setBusy(false);
    }
  }

  async function saveAddress(
    name: string,
    protocol: string,
    url: string,
    k?: string,
  ) {
    const p = await api.addProvider({ name, protocol, base_url: url, key: k });
    await api.testProvider(p.id);
  }

  async function goNext() {
    setBusy(true);
    setError("");
    try {
      const ready = way !== null && passed[way] === true;
      if (ready && way === "ollama")
        await saveAddress("Ollama", "openai", ollamaUrl, undefined);
      if (ready && way === "cloud") {
        const t = templates.find((x) => x.name === cloud);
        await saveAddress(
          cloud,
          t?.protocol ?? "openai",
          cloudUrl ?? t?.base_url ?? "",
          key,
        );
      }
      next();
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "存不起來");
      setBusy(false);
    }
  }

  const existing = (saved?.length ?? 0) > 0;
  const toggle = (w: Way) => {
    setOpen(open === w ? null : w);
    setWay(w);
  };
  const t = templates.find((x) => x.name === cloud);
  const ollamaHint =
    scan.state === "scanning"
      ? "正在找…"
      : scan.state === "found"
        ? `找到 ${hostOf(scan.url)}`
        : "沒找到，可以自己填網址";

  return (
    <>
      {existing && (
        <p className="setup-have msg ok">
          <CircleCheck size={18} />
          已經接好「{saved?.[0]?.name}」，可以直接下一步
        </p>
      )}
      <ul className="setup-card">
        <Row
          icon={<Cpu size={20} />}
          title="區網 Ollama"
          hint={ollamaHint}
          open={open === "ollama"}
          passed={passed.ollama === true}
          toggle={() => toggle("ollama")}
        >
          <label className="field">
            <span>網址</span>
            <input
              className="mono"
              value={ollamaUrl}
              placeholder="http://主機:11434/v1"
              onChange={(e) => {
                setOllamaUrl(e.target.value);
                mark("ollama", false);
                setFound(null);
              }}
            />
          </label>
          <TestLine
            key={ollamaUrl}
            url={ollamaUrl}
            protocol="openai"
            autoResult={found}
            onPassed={(ok) => mark("ollama", ok)}
          />
        </Row>
        <Row
          icon={<CloudCog size={20} />}
          title="雲端 API"
          hint="貼一把金鑰"
          open={open === "cloud"}
          passed={passed.cloud === true}
          toggle={() => toggle("cloud")}
        >
          <Segmented
            label="雲端服務"
            value={cloud}
            options={templates.map((x) => ({ value: x.name, label: x.name }))}
            onChange={(v) => {
              setCloud(v);
              setCloudUrl(null);
              mark("cloud", false);
            }}
          />
          <label className="field">
            <span>金鑰</span>
            <input
              type="password"
              autoComplete="off"
              value={key}
              onChange={(e) => {
                setKey(e.target.value);
                mark("cloud", false);
              }}
            />
          </label>
          <label className="field">
            <span>網址</span>
            <input
              className="mono"
              value={cloudUrl ?? t?.base_url ?? ""}
              onChange={(e) => {
                setCloudUrl(e.target.value);
                mark("cloud", false);
              }}
            />
          </label>
          <TestLine
            key={`${cloud}-${key}-${cloudUrl}`}
            url={cloudUrl ?? t?.base_url ?? ""}
            protocol={t?.protocol ?? "openai"}
            keyText={key}
            onPassed={(ok) => mark("cloud", ok)}
          />
        </Row>
        <Row
          icon={<Terminal size={20} />}
          title="Claude Code / Codex"
          hint="用你的訂閱"
          open={open === "agent"}
          passed={passed.agent === true}
          toggle={() => toggle("agent")}
        >
          <AgentCardGrid
            agents={agents}
            chosen={agentPick}
            results={results}
            disabled={busy}
            onPick={pickAgent}
          />
        </Row>
      </ul>
      {error && <p className="msg bad">{error}</p>}
      <SetupNav
        onBack={null}
        nextDisabled={busy || !canNext({ existing, way, passed })}
        onNext={goNext}
      />
    </>
  );
}
