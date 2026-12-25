import {
  CircleCheck,
  CloudCog,
  Cpu,
  ExternalLink,
  Terminal,
} from "lucide-react";
import { type ReactNode, useCallback, useEffect, useState } from "react";
import { useT } from "../../i18n";
import {
  type AgentTemplate,
  type AgentTest,
  ApiError,
  api,
  type Provider,
  type ProviderTemplate,
} from "../../lib/api";
import { AgentCardGrid } from "../../ui/AgentCards";
import { Disclosure } from "../../ui/Disclosure";
import { RowButton } from "../../ui/RowButton";
import { Segmented } from "../../ui/Segmented";
import { TextField } from "../../ui/TextField";
import { CheckLine } from "./AddressRow";
import { SetupNav } from "./SetupFrame";
import {
  type Check,
  CLOUD_KEY_PAGES,
  canNext,
  hostOf,
  serviceOfKey,
  type Way,
} from "./setupState";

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
  const t = useT();
  const label = t("setup.testPassed");
  return (
    <li className={open ? "setup-row open" : "setup-row"}>
      <RowButton
        className="setup-row-head"
        aria-expanded={open}
        onClick={toggle}
      >
        {icon}
        <span className="setup-row-text">
          <b>{title}</b>
          <span>{hint}</span>
        </span>
        {passed && (
          <CircleCheck className="tick" size={20} aria-label={label} />
        )}
      </RowButton>
      {open && <div className="setup-row-body">{children}</div>}
    </li>
  );
}

/** Step 2: connect one model service; "下一步" tries it, then saves it. */
export function StepModel({ next }: { next: () => void }) {
  const t = useT();
  const [saved, setSaved] = useState<Provider[] | null>(null);
  const [way, setWay] = useState<Way | null>(null);
  const [open, setOpen] = useState<Way | null>(null);
  const [checks, setChecks] = useState<Partial<Record<Way, Check>>>({});
  const [agentPassed, setAgentPassed] = useState(false);
  const [scan, setScan] = useState<Scan>({ state: "scanning" });
  const [ollamaUrl, setOllamaUrl] = useState("");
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
    (w: Way, check?: Check) => setChecks((all) => ({ ...all, [w]: check })),
    [],
  );

  useEffect(() => {
    api
      .providers()
      .then(setSaved)
      .catch(() => setSaved([]));
    api
      .providerTemplates()
      .then((all) => setTemplates(all.filter((x) => x.name in CLOUD_KEY_PAGES)))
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
        mark("ollama", r ?? undefined);
        if (r?.ok) setWay((w) => w ?? "ollama");
      })
      .catch(() => setScan({ state: "none" }));
  }, [mark]);

  async function pickAgent(a: AgentTemplate) {
    setBusy(true);
    setError("");
    setAgentPick(a.kind);
    setAgentPassed(false);
    try {
      if (agentSaved !== null) await api.deleteProvider(agentSaved);
      setAgentSaved(null);
      const p = await api.addAgent({ mode: "agent", agent_kind: a.kind });
      const r = await api.testAgent(p.id);
      setResults((all) => ({ ...all, [a.kind]: r }));
      if (r.state === "ok") setAgentSaved(p.id);
      else await api.deleteProvider(p.id);
      setAgentPassed(r.state === "ok");
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("setup.testFailed"));
    } finally {
      setBusy(false);
    }
  }

  /** Tries the chosen address and saves it; false when it does not answer. */
  async function connect(w: "ollama" | "cloud") {
    const { name, protocol, url, key: k } = { key: undefined, ...address[w] };
    if (!passes(w)) {
      mark(w, "trying");
      setOpen(w);
      try {
        const r = await api.testAddress(url, protocol, k);
        mark(w, r);
        if (!r.ok) return false;
      } catch (e) {
        mark(w);
        throw e;
      }
    }
    const p = await api.addProvider({ name, protocol, base_url: url, key: k });
    await api.testProvider(p.id);
    return true;
  }

  async function goNext() {
    setBusy(true);
    setError("");
    try {
      const w = way !== "agent" && way !== null && ready[way] ? way : null;
      if (w === null || (await connect(w))) next();
      else setBusy(false);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("setup.saveFailed"));
      setBusy(false);
    }
  }

  const existing = (saved?.length ?? 0) > 0;
  const toggle = (w: Way) => {
    const closing = open === w;
    setOpen(closing ? null : w);
    // with a service already there, a closed row is one the user gave up on
    setWay(closing && existing ? null : w);
  };
  const tpl = templates.find((x) => x.name === cloud);
  const address = {
    ollama: { name: "Ollama", protocol: "openai", url: ollamaUrl.trim() },
    cloud: {
      name: cloud,
      protocol: tpl?.protocol ?? "openai",
      url: (cloudUrl ?? tpl?.base_url ?? "").trim(),
      key,
    },
  };
  const pickCloud = (name: string) => {
    setCloud(name);
    setCloudUrl(null);
  };
  /** A key says whose it is by how it starts: nobody has to pick the service as well. */
  const typeKey = (k: string) => {
    setKey(k);
    mark("cloud");
    const whose = serviceOfKey(k);
    // an address typed by hand stays: some other service speaks through it
    if (
      whose &&
      whose !== cloud &&
      cloudUrl === null &&
      templates.some((x) => x.name === whose)
    )
      pickCloud(whose);
  };
  const ready = {
    ollama: address.ollama.url !== "",
    cloud: address.cloud.url !== "" && key.trim() !== "",
    agent: agentPassed,
  };
  const passes = (w: "ollama" | "cloud") => {
    const c = checks[w];
    return c !== undefined && c !== "trying" && c.ok;
  };
  const ollamaHint =
    scan.state === "scanning"
      ? t("setup.scanning")
      : scan.state === "found"
        ? t("setup.foundHost", { host: hostOf(scan.url) })
        : t("setup.notFound");

  return (
    <>
      {existing && (
        <p className="setup-have msg ok">
          <CircleCheck size={18} />
          {t("setup.haveService", { name: saved?.[0]?.name ?? "" })}
        </p>
      )}
      <ul className="setup-card">
        <Row
          icon={<CloudCog size={20} />}
          title={t("setup.cloudTitle")}
          hint={t("setup.cloudHint")}
          open={open === "cloud"}
          passed={passes("cloud")}
          toggle={() => toggle("cloud")}
        >
          <Segmented
            label={t("setup.cloudService")}
            value={cloud}
            options={templates.map((x) => ({ value: x.name, label: x.name }))}
            onChange={(v) => {
              pickCloud(v);
              mark("cloud");
            }}
          />
          <div className="field">
            <span>{t("setup.key")}</span>
            <TextField
              aria-label={t("setup.key")}
              type="password"
              autoComplete="off"
              value={key}
              onChange={(e) => typeKey(e.target.value)}
            />
          </div>
          <a
            className="btn sm setup-get-key"
            href={CLOUD_KEY_PAGES[cloud]}
            target="_blank"
            rel="noopener noreferrer"
          >
            {t("setup.getKey", { name: cloud })}
            <ExternalLink size={16} aria-hidden="true" />
          </a>
          <Disclosure title={t("setup.otherAddress")}>
            <div className="field">
              <span>{t("setup.address")}</span>
              <TextField
                aria-label={t("setup.address")}
                className="mono"
                value={cloudUrl ?? tpl?.base_url ?? ""}
                onChange={(e) => {
                  setCloudUrl(e.target.value);
                  mark("cloud");
                }}
              />
            </div>
          </Disclosure>
          <CheckLine check={checks.cloud} />
        </Row>
        <Row
          icon={<Terminal size={20} />}
          title={t("setup.agentTitle")}
          hint={t("setup.agentHint")}
          open={open === "agent"}
          passed={agentPassed}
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
        <Row
          icon={<Cpu size={20} />}
          title={t("setup.ollamaTitle")}
          hint={ollamaHint}
          open={open === "ollama"}
          passed={passes("ollama")}
          toggle={() => toggle("ollama")}
        >
          <div className="field">
            <span>{t("setup.address")}</span>
            <TextField
              aria-label={t("setup.address")}
              className="mono"
              value={ollamaUrl}
              placeholder={t("setup.hostPlaceholder")}
              onChange={(e) => {
                setOllamaUrl(e.target.value);
                mark("ollama");
              }}
            />
          </div>
          <CheckLine check={checks.ollama} />
        </Row>
      </ul>
      {error && <p className="msg bad">{error}</p>}
      <SetupNav
        onBack={null}
        nextDisabled={busy || !canNext({ existing, way, ready })}
        onNext={goNext}
      />
    </>
  );
}
