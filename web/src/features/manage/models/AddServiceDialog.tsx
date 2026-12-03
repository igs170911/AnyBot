import { CircleAlert, CircleCheck, RefreshCw } from "lucide-react";
import { useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import {
  ApiError,
  api,
  type ProviderTemplate,
  type TestResult,
} from "../../../lib/api";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { FieldRow } from "../../../ui/FieldRow";
import { Segmented } from "../../../ui/Segmented";
import { TextField } from "../../../ui/TextField";
import { AgentCards, useAgentAdd } from "./AgentCards";

export function AddServiceDialog({
  onClose,
  onAdded,
}: {
  onClose: () => void;
  onAdded: () => void;
}) {
  const [templates, setTemplates] = useState<ProviderTemplate[]>([]);
  useT();
  // "" is the custom entry: the template with no address
  const [chosen, setChosen] = useState("");
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [protocol, setProtocol] = useState("openai");
  const [key, setKey] = useState("");
  const [result, setResult] = useState<TestResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [way, setWay] = useState<"api" | "agent">("api");

  useEffect(() => {
    api
      .providerTemplates()
      .then(setTemplates)
      .catch(() => setError(t("models.add.templatesFailed")));
  }, []);

  function pick(label: string) {
    setChosen(label);
    setResult(null);
    const tpl = templates.find((x) => x.name === label);
    if (!tpl) return;
    setName(tpl.base_url ? tpl.name : "");
    setUrl(tpl.base_url);
    setProtocol(tpl.protocol);
  }

  async function test() {
    setBusy(true);
    setResult(null);
    try {
      setResult(await api.testAddress(url, protocol, key));
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("models.testFailed"));
    } finally {
      setBusy(false);
    }
  }

  async function add() {
    setBusy(true);
    setError("");
    try {
      const p = await api.addProvider({ name, protocol, base_url: url, key });
      await api.testProvider(p.id);
      onAdded();
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("models.agent.addFailed"));
      setBusy(false);
    }
  }

  const agent = useAgentAdd(way === "agent");
  const agentFooter = (
    <>
      <Button onClick={agent.added ? onAdded : onClose}>
        {agent.added ? t("common.done") : t("common.cancel")}
      </Button>
      <Button
        variant="primary"
        disabled={agent.busy || !agent.current || !agent.launch.trim()}
        onClick={() => agent.current && agent.add(agent.current, agent.launch)}
      >
        {t("models.agent.addAndTest")}
      </Button>
    </>
  );

  return (
    <Dialog
      title={t("models.addService")}
      onClose={agent.added ? onAdded : onClose}
      wide={way === "agent"}
      footer={way === "agent" ? agentFooter : undefined}
      confirm={{
        label: t("models.add.submit"),
        disabled: busy || !name.trim() || !url.trim(),
        onClick: () => void add(),
      }}
    >
      <Segmented
        label={t("models.add.way")}
        value={way}
        options={[
          { value: "api", label: "API" },
          { value: "agent", label: t("models.agent.title") },
        ]}
        onChange={setWay}
      />
      {way === "agent" ? (
        <AgentCards agent={agent} />
      ) : (
        <>
          <Segmented
            label={t("models.add.template")}
            value={chosen || (templates.find((x) => !x.base_url)?.name ?? "")}
            options={templates.map((x) => ({
              value: x.name,
              label: x.base_url ? x.name : t("models.add.custom"),
            }))}
            onChange={pick}
          />
          <FieldRow label={t("models.add.name")} stacked>
            <TextField
              aria-label={t("models.add.name")}
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          </FieldRow>
          <FieldRow label={t("models.add.url")} stacked>
            <TextField
              aria-label={t("models.add.url")}
              className="mono"
              value={url}
              placeholder={t("models.add.urlHint")}
              onChange={(e) => {
                setUrl(e.target.value);
                setResult(null);
              }}
            />
          </FieldRow>
          <FieldRow label={t("models.key.label")} stacked>
            <TextField
              aria-label={t("models.key.label")}
              type="password"
              autoComplete="off"
              value={key}
              placeholder={t("models.add.keyHint")}
              onChange={(e) => {
                setKey(e.target.value);
                setResult(null);
              }}
            />
          </FieldRow>
          <div className="test-row">
            <Button disabled={busy || !url} onClick={test}>
              <RefreshCw size={16} />
              {t("models.add.testConn")}
            </Button>
            {result?.ok === true && (
              <span className="msg ok">
                <CircleCheck size={16} />
                {t("models.add.connected", { n: result.models.length })}
              </span>
            )}
            {result?.ok === false && (
              <span className="msg bad">
                <CircleAlert size={16} />
                {result.error.message}
              </span>
            )}
          </div>
          {error && <p className="msg bad">{error}</p>}
        </>
      )}
    </Dialog>
  );
}
