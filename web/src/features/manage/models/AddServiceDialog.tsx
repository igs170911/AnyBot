import { CircleAlert } from "lucide-react";
import { useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import { ApiError, api, type ProviderTemplate } from "../../../lib/api";
import { codedText } from "../../../lib/codedText";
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
  /** Why the service did not answer; adding again keeps it anyway. */
  const [refused, setRefused] = useState("");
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
    setRefused("");
    const tpl = templates.find((x) => x.name === label);
    if (!tpl) return;
    setName(tpl.base_url ? tpl.name : "");
    setUrl(tpl.base_url);
    setProtocol(tpl.protocol);
  }

  /** Tries the address first, so a wrong one never becomes a dead service. */
  async function add() {
    setBusy(true);
    setError("");
    try {
      if (!refused) {
        const r = await api.testAddress(url, protocol, key);
        if (!r.ok) {
          setRefused(codedText(r.error.message));
          setBusy(false);
          return;
        }
      }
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
        label: busy
          ? t("models.add.trying")
          : t(refused ? "models.add.anyway" : "models.add.submit"),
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
                setRefused("");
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
                setRefused("");
              }}
            />
          </FieldRow>
          {refused && (
            <p className="msg bad">
              <CircleAlert size={16} />
              {refused}
            </p>
          )}
          {error && <p className="msg bad">{error}</p>}
        </>
      )}
    </Dialog>
  );
}
